//! The agent plugins in `plugins/` and the marketplaces that list them: what a
//! version bump or a change to the note lint could leave behind.

use std::path::{Path, PathBuf};

use cl_vault::NoteKind;
use serde_json::Value;

#[path = "plugins/features.rs"]
mod features;

const CLAUDE: &str = "plugins/claude-code";
const CODEX: &str = "plugins/codex";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A text file of the repository, with line endings as git may check them out.
fn read(rel: &str) -> String {
    let path = repo().join(rel);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The folder of the bridge's source files.
const BRIDGE: &str = "crates/codelore-mcp/src";

/// The text of the bridge's source files, those of its tests left out: the
/// bridge is several files, and a sentence only a test says is not one the
/// bridge says.
fn bridge_source() -> String {
    fn collect(dir: &Path, text: &mut String) {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        paths.sort();
        for path in paths {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() && name != "tests" {
                collect(&path, text);
            } else if path.is_file() && name.ends_with(".rs") && name != "tests.rs" {
                let source = std::fs::read_to_string(&path).unwrap();
                text.push_str(&source.replace("\r\n", "\n"));
            }
        }
    }
    let mut text = String::new();
    collect(&repo().join(BRIDGE), &mut text);
    text
}

fn json(rel: &str) -> Value {
    serde_json::from_str(&read(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The value of `key` in a skill's YAML frontmatter.
fn frontmatter(text: &str, key: &str) -> Option<String> {
    let body = text.strip_prefix("---\n")?;
    let end = body.find("\n---")?;
    body[..end].lines().find_map(|line| {
        line.strip_prefix(key)
            .and_then(|rest| rest.strip_prefix(':'))
            .map(|value| value.trim().to_string())
    })
}

#[test]
fn plugin_versions_follow_the_workspace() {
    for manifest in [
        format!("{CLAUDE}/.claude-plugin/plugin.json"),
        format!("{CODEX}/.codex-plugin/plugin.json"),
    ] {
        let manifest_json = json(&manifest);
        assert_eq!(manifest_json["name"], "codelore", "{manifest}");
        assert_eq!(
            manifest_json["version"],
            env!("CARGO_PKG_VERSION"),
            "{manifest}"
        );
    }
}

#[test]
fn both_plugins_start_the_same_server_and_hook() {
    let codex = json(&format!("{CODEX}/.mcp.json"));
    assert_eq!(json(&format!("{CLAUDE}/.mcp.json")), codex);
    let server = &codex["mcpServers"]["codelore"];
    assert_eq!(server["command"], "codelore-mcp");
    // Without `cwd` the agent starts the server in the session's folder, which
    // `codelore-mcp` takes as the default repository. Codex's portable format
    // (`type: stdio`) would start it in the plugin's own folder instead.
    assert!(server.get("cwd").is_none() && server.get("type").is_none());

    for plugin in [CLAUDE, CODEX] {
        let hooks = json(&format!("{plugin}/hooks/hooks.json"));
        let groups = hooks["hooks"]["SessionStart"].as_array().expect(plugin);
        let commands: Vec<&str> = groups
            .iter()
            .flat_map(|group| group["hooks"].as_array().into_iter().flatten())
            .filter_map(|hook| hook["command"].as_str())
            .collect();
        let expected = if plugin == CODEX {
            "codelore hook session-start --agent codex"
        } else {
            "codelore hook session-start"
        };
        assert_eq!(commands, [expected], "{plugin}");

        // At the end of a turn only Claude Code asks: the answer that holds
        // the agent to a sync is Claude Code's, and the hook itself says
        // nothing to another host.
        let stops: Vec<&str> = hooks["hooks"]["Stop"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|group| group["hooks"].as_array().into_iter().flatten())
            .filter_map(|hook| hook["command"].as_str())
            .collect();
        if plugin == CLAUDE {
            assert_eq!(stops, ["codelore hook stop"], "{plugin}");
        } else {
            assert!(stops.is_empty(), "{plugin}: {stops:?}");
        }
        // Before a tool call both plugins ask, each with its host's tool
        // names. The matcher is a list of exact names. Claude Code: the file
        // tools, the search tools and the two shells. Codex: `apply_patch`,
        // the tool that edits files (its matcher also accepts `Edit` and
        // `Write` as aliases), and `Bash`, the name Codex gives its shell
        // tools; Codex has no tool for search.
        let uses = hooks["hooks"]["PreToolUse"].as_array().expect(plugin);
        assert_eq!(uses.len(), 1, "{plugin}");
        let (matcher, command) = if plugin == CLAUDE {
            (
                "Read|Edit|Write|NotebookEdit|Grep|Glob|Bash|PowerShell",
                "codelore hook tool-use",
            )
        } else {
            ("apply_patch|Bash", "codelore hook tool-use --agent codex")
        };
        assert_eq!(uses[0]["matcher"], matcher, "{plugin}");
        let commands: Vec<&str> = uses[0]["hooks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|hook| hook["command"].as_str())
            .collect();
        assert_eq!(commands, [command], "{plugin}");
        // No other event has a hook; one added here needs a test of its own.
        let mut events: Vec<&str> = hooks["hooks"]
            .as_object()
            .expect(plugin)
            .keys()
            .map(String::as_str)
            .collect();
        events.sort_unstable();
        let expected: &[&str] = if plugin == CLAUDE {
            &["PreToolUse", "SessionStart", "Stop"]
        } else {
            &["PreToolUse", "SessionStart"]
        };
        assert_eq!(events, expected, "{plugin}");
    }
}

/// A hook that hangs would hold every turn of the agent. Codex waits 600
/// seconds for a hook that sets no `timeout`, so each of its hooks sets one.
#[test]
fn every_hook_of_the_plugins_has_a_short_timeout() {
    for (plugin, count) in [(CLAUDE, 3), (CODEX, 2)] {
        every_hook_has_a_short_timeout(plugin, count);
    }
}

fn every_hook_has_a_short_timeout(plugin: &str, count: usize) {
    let hooks = json(&format!("{plugin}/hooks/hooks.json"));
    let mut seen = 0;
    for (event, groups) in hooks["hooks"].as_object().unwrap() {
        for hook in groups
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|group| group["hooks"].as_array().into_iter().flatten())
        {
            assert_eq!(hook["type"], "command", "{event}");
            let timeout = hook["timeout"].as_u64().expect(event);
            // The hook before a tool call runs at every file and shell call.
            let longest = if event == "PreToolUse" { 5 } else { 10 };
            assert!((1..=longest).contains(&timeout), "{event}: {timeout} s");
            seen += 1;
        }
    }
    assert_eq!(seen, count, "{plugin}");
}

/// The order at the end of a turn tells the agent to launch note-writers
/// "if its answer says that notes wait for an explanation": the answer of
/// `sync_wiki` must say it in those words, and the agent and the skills must
/// know what a sync alone is.
#[test]
fn the_sync_order_follows_what_a_sync_answers() {
    const PHRASE: &str = "notes wait for an explanation";
    let bridge = bridge_source();
    assert!(bridge.contains(&format!("{{}} {PHRASE}: ")), "the bridge");
    let briefing = read("crates/cl-wiki/src/briefing.rs");
    assert!(
        briefing.contains(&format!("If its answer says that {PHRASE}, ")),
        "the briefing"
    );
    assert!(briefing.contains("call the MCP tool `sync_wiki` once"));

    let agent = read(&format!("{CLAUDE}/agents/note-writer.md"));
    assert!(
        frontmatter(&agent, "description")
            .unwrap()
            .contains("to sync a wiki that is behind the code"),
        "the agent's description says when else to launch it"
    );
    assert!(
        agent.contains("If the prompt asks for a sync, step 1 of the skill does it.")
            && agent.contains("the wiki is up to date and no note waits"),
        "the agent"
    );
    // The briefing's order to sync is carried out by the skill's first step.
    for skill in [
        format!("{CLAUDE}/skills/write-notes/SKILL.md"),
        format!("{CODEX}/skills/write-notes/SKILL.md"),
    ] {
        let text = read(&skill);
        assert!(text.contains("1. Call `sync_wiki` once."), "{skill}");
        assert!(
            text.contains("order a sync alone, when the wiki is behind the code and no note waits"),
            "{skill}"
        );
    }
}

#[test]
fn codex_manifest_points_at_files_that_exist() {
    let root = repo().join(CODEX);
    let manifest = json(&format!("{CODEX}/.codex-plugin/plugin.json"));
    let interface = &manifest["interface"];
    for value in [
        &manifest["skills"],
        &manifest["mcpServers"],
        &manifest["hooks"],
        &interface["logo"],
        &interface["composerIcon"],
    ] {
        let path = value.as_str().expect("a path");
        assert!(path.starts_with("./"), "`{path}` must start with ./");
        assert!(root.join(path).exists(), "`{path}` is missing");
    }
    // Codex's own limits for what it shows in its plugin list.
    let short = interface["shortDescription"].as_str().unwrap();
    assert!(short.chars().count() <= 30, "{short}");
    let prompts = interface["defaultPrompt"].as_array().unwrap();
    assert!(prompts.len() <= 3);
    for prompt in prompts {
        assert!(prompt.as_str().unwrap().chars().count() <= 128, "{prompt}");
    }
}

#[test]
fn every_marketplace_lists_a_plugin_that_exists() {
    // (marketplace file, marketplace root, manifest the plugin must have)
    let marketplaces = [
        (
            ".claude-plugin/marketplace.json",
            "",
            ".claude-plugin/plugin.json",
        ),
        (
            "plugins/.claude-plugin/marketplace.json",
            "plugins",
            ".claude-plugin/plugin.json",
        ),
        (
            ".agents/plugins/marketplace.json",
            "",
            ".codex-plugin/plugin.json",
        ),
        (
            "plugins/.agents/plugins/marketplace.json",
            "plugins",
            ".codex-plugin/plugin.json",
        ),
    ];
    for (file, root, manifest) in marketplaces {
        let marketplace = json(file);
        // The marketplace keeps its old name until the repository is renamed;
        // the plugin in it is CodeLore.
        assert_eq!(marketplace["name"], "codewiki", "{file}");
        let plugins = marketplace["plugins"].as_array().expect(file);
        assert_eq!(plugins.len(), 1, "{file}");
        assert_eq!(plugins[0]["name"], "codelore", "{file}");
        // Claude Code takes a path; Codex a `local` source with a path. Both
        // are relative to the marketplace root.
        let source = &plugins[0]["source"];
        let path = source
            .as_str()
            .or_else(|| source["path"].as_str())
            .expect(file);
        assert!(path.starts_with("./"), "{file}: {path}");
        assert!(
            repo().join(root).join(path).join(manifest).is_file(),
            "{file}: {path} has no {manifest}"
        );
    }
}

#[test]
fn the_legacy_texts_name_the_old_plugin_and_the_renamed_one() {
    use cl_wiki::briefing::{Host, LEGACY_CLAUDE_TOOL_PREFIX, legacy_notice, plugin_name};
    let claude = json(".claude-plugin/marketplace.json");
    let marketplace = claude["name"].as_str().unwrap();
    let renamed = claude["plugins"][0]["name"].as_str().unwrap();
    // The plugin of before the rename, which the marketplace renames.
    let renames = claude["renames"].as_object().expect("the renames");
    let (old, new) = renames.iter().next().unwrap();
    assert_eq!(new, renamed);
    // Its server had the plugin's name, and Claude Code names a plugin's
    // tools `mcp__plugin_<plugin>_<server>__`.
    let old_mcp = serde_json::from_str::<Value>(
        &std::process::Command::new("git")
            .args(["show", "v0.10.0:plugins/claude-code/.mcp.json"])
            .current_dir(repo())
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default(),
    )
    .ok();
    let old_mcp_known = old_mcp.is_some();
    if let Some(old_mcp) = old_mcp {
        assert!(
            old_mcp["mcpServers"].get(old.as_str()).is_some(),
            "{old_mcp}"
        );
    }
    assert_eq!(
        LEGACY_CLAUDE_TOOL_PREFIX,
        format!("mcp__plugin_{old}_{old}__")
    );
    // The orders of a session the old plugin started name its agents,
    // which had the names of the renamed plugin's.
    assert_eq!(plugin_name(true), old);
    assert_eq!(plugin_name(false), renamed);
    for agent in ["note-writer", "proposal-reviewer"] {
        assert!(
            repo()
                .join(format!("plugins/claude-code/agents/{agent}.md"))
                .is_file()
        );
        let old_agent = std::process::Command::new("git")
            .args(["cat-file", "-e"])
            .arg(format!("v0.10.0:plugins/claude-code/agents/{agent}.md"))
            .current_dir(repo())
            .status();
        // A checkout without the tag cannot tell.
        if let Ok(status) = old_agent
            && old_mcp_known
        {
            assert!(status.success(), "v0.10.0 had no agent {agent}");
        }
    }
    assert!(legacy_notice(Host::ClaudeCode).contains(&format!(
        "`claude plugin marketplace update {marketplace}` brings the renamed plugin `{renamed}@{marketplace}`."
    )));
    let codex = json(".agents/plugins/marketplace.json");
    let codex_marketplace = codex["name"].as_str().unwrap();
    let codex_plugin = codex["plugins"][0]["name"].as_str().unwrap();
    assert!(legacy_notice(Host::Codex).contains(&format!(
        "`codex plugin remove {old}@{codex_marketplace}`, then `codex plugin add {codex_plugin}@{codex_marketplace}`"
    )));
    // The programs under the old names mark what they start with the
    // variable the hooks read.
    assert!(read("crates/legacy-names/src/lib.rs").contains(&format!(
        "pub const LEGACY_ENV: &str = \"{}\";",
        cl_core::env::LEGACY_ENV
    )));
}

/// The folders a `marketplace add` command checks out: Claude Code's
/// `--sparse` takes every word after it, Codex's one word per flag.
fn sparse_paths<'a>(cli: &str, args: &'a str) -> Vec<&'a str> {
    let mut paths = Vec::new();
    let mut taking = false;
    for word in args.split_whitespace() {
        if word.starts_with("--") {
            taking = word == "--sparse";
        } else if taking {
            paths.push(word);
            taking = cli == "claude";
        }
    }
    paths
}

#[test]
fn repository_marketplace_checks_out_only_the_plugin() {
    // Adding the repository at GitHub as a marketplace clones it. The commands
    // the docs give name the folders to check out, so the clone holds the
    // marketplace file and the plugin, not the whole repository.
    // (document, agent's command, marketplace file)
    let docs = [
        ("README.md", "claude", ".claude-plugin/marketplace.json"),
        (
            "plugins/claude-code/README.md",
            "claude",
            ".claude-plugin/marketplace.json",
        ),
        ("README.md", "codex", ".agents/plugins/marketplace.json"),
        (
            "plugins/codex/README.md",
            "codex",
            ".agents/plugins/marketplace.json",
        ),
    ];
    for (doc, cli, file) in docs {
        let source = &json(file)["plugins"][0]["source"];
        let plugin = source
            .as_str()
            .or_else(|| source["path"].as_str())
            .and_then(|path| path.strip_prefix("./"))
            .expect(file);
        let mut needed = vec![file.rsplit_once('/').expect(file).0, plugin];
        needed.sort();

        let add = format!("{cli} plugin marketplace add Fly-onlyone/CodeWiki");
        let text = read(doc);
        let commands: Vec<&str> = text
            .lines()
            .filter_map(|line| {
                let at = line.find(&add)?;
                line[at + add.len()..].split('`').next()
            })
            .collect();
        assert!(!commands.is_empty(), "{doc} has no `{add}`");
        for args in commands {
            let mut paths = sparse_paths(cli, args);
            paths.sort();
            assert_eq!(paths, needed, "{doc}: `{add}{args}`");
        }
    }
}

#[test]
fn codex_skills_are_named_after_their_folders() {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(repo().join(CODEX).join("skills")).unwrap() {
        let folder = entry.unwrap().file_name().to_string_lossy().into_owned();
        let text = read(&format!("{CODEX}/skills/{folder}/SKILL.md"));
        assert_eq!(
            frontmatter(&text, "name").as_deref(),
            Some(folder.as_str()),
            "{folder}"
        );
        assert!(
            frontmatter(&text, "description").is_some_and(|d| !d.is_empty()),
            "{folder} has no description"
        );
        names.push(folder);
    }
    names.sort();
    assert_eq!(
        names,
        [
            "review-proposals",
            "using-codelore",
            "wiki-note-style",
            "write-features",
            "write-notes"
        ]
    );
}

/// Whether notes of `kind` follow a section template. A new kind does not
/// compile here until it is sorted in, and then the skill must list it.
fn has_template(kind: NoteKind) -> bool {
    use NoteKind::*;
    match kind {
        Home | Index => false,
        Flow | Concept | Pattern | Integration | Operations | Glossary | Decision | Suite
        | Workflow => true,
    }
}

#[test]
fn note_style_skill_follows_the_lint() {
    use NoteKind::*;
    let skill = read(&format!("{CODEX}/skills/wiki-note-style/SKILL.md"));
    for kind in [
        Home,
        Index,
        Flow,
        Concept,
        Pattern,
        Integration,
        Operations,
        Glossary,
        Decision,
        Suite,
        Workflow,
    ] {
        assert_eq!(has_template(kind), !kind.sections().is_empty(), "{kind:?}");
        if has_template(kind) {
            let template = kind.sections().join(", ");
            assert!(
                skill.contains(&template),
                "the skill lacks the {kind:?} template: {template}"
            );
        }
    }
    let length = format!(
        "{} to {} words",
        cl_vault::lint::MIN_WORDS,
        cl_vault::lint::MAX_WORDS
    );
    assert!(skill.contains(&length), "the skill lacks `{length}`");
    // The kinds with a limit of their own.
    for (kind, limit) in [
        (Concept, cl_vault::lint::CONCEPT_MAX_WORDS),
        (Suite, cl_vault::lint::CONCEPT_MAX_WORDS),
        (Workflow, cl_vault::lint::CONCEPT_MAX_WORDS),
        (Integration, cl_vault::lint::INTEGRATION_MAX_WORDS),
    ] {
        assert_eq!(cl_vault::lint::max_words(kind), limit);
        let length = format!("{limit} words");
        assert!(skill.contains(&length), "the skill lacks `{length}`");
    }
    assert_eq!(cl_vault::lint::max_words(Flow), cl_vault::lint::MAX_WORDS);
    // The CI notes: a diagram belongs in a flow, workflow or operations note,
    // and a command keeps its expressions as written.
    for needle in [
        "- Put Mermaid diagrams only in architecture flow, CI workflow and operations notes.",
        "In a CI workflow note, CodeLore writes **Source**, **Triggers** and **Jobs**",
        "Name a secret or an environment variable, never give its value: a command keeps an expression of `env`, `secrets` or `vars` as written, and a literal credential in a command is replaced by its name.",
    ] {
        assert!(skill.contains(needle), "the skill lacks `{needle}`");
    }
    // The suite note shares the concept note's limit, and the skill says so.
    assert!(
        skill.contains("module, crate, type or test suite note"),
        "the skill gives the suite note no limit of its own"
    );
}

/// The fenced blocks of `text` that are marked with `language`.
fn fenced(text: &str, language: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<String> = None;
    for line in text.lines() {
        match open.take() {
            Some(block) if line.trim() == "```" => blocks.push(block),
            Some(block) => open = Some(format!("{block}{line}\n")),
            None if line.trim() == format!("```{language}") => open = Some(String::new()),
            None => {}
        }
    }
    blocks
}

#[test]
fn claude_skills_are_named_after_their_folders() {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(repo().join(CLAUDE).join("skills")).unwrap() {
        let folder = entry.unwrap().file_name().to_string_lossy().into_owned();
        let text = read(&format!("{CLAUDE}/skills/{folder}/SKILL.md"));
        assert_eq!(
            frontmatter(&text, "name").as_deref(),
            Some(folder.as_str()),
            "{folder}"
        );
        assert!(
            frontmatter(&text, "description").is_some_and(|d| !d.is_empty()),
            "{folder} has no description"
        );
        names.push(folder);
    }
    // Claude Code makes a skill a slash command by its folder's name:
    // `/codelore:write-notes`.
    names.sort();
    assert_eq!(names, ["using-codelore", "write-features", "write-notes"]);
}

#[test]
fn write_notes_skills_follow_the_tools_and_the_limits() {
    for (plugin, model) in [(CLAUDE, "claude-code"), (CODEX, "codex")] {
        write_notes_skill_follows_the_tools_and_the_limits(plugin, model);
    }
    // Both plugins hand an agent the same pictures reference.
    assert_eq!(
        read(&format!("{CLAUDE}/skills/write-notes/pictures.md")),
        read(&format!("{CODEX}/skills/write-notes/pictures.md"))
    );
}

/// The part "Notes about CI" of a skill: from its heading to the next
/// heading of the same level or a higher one.
fn ci_part(text: &str) -> String {
    let start = text.find("### Notes about CI").expect("the part exists");
    let rest = &text[start + 1..];
    let end = ["\n## ", "\n### "]
        .iter()
        .filter_map(|heading| rest.find(heading))
        .min()
        .map_or(text.len(), |at| start + 1 + at);
    text[start..end].to_string()
}

#[test]
fn the_claude_readme_names_the_notes_about_ci() {
    let readme = read(&format!("{CLAUDE}/README.md"));
    for needle in [
        "- **CI.** A workflow note (`CI Workflow (<file>)`) has `Source`, `Triggers` and `Jobs` from CodeLore",
        "Claude writes `What it checks`, `When it fails` and `Run it locally`",
        "Secrets and environment variables are named, never valued.",
        "Claude explains the path from a push to a release in words.",
    ] {
        assert!(readme.contains(needle), "the README lacks `{needle}`");
    }
}

fn write_notes_skill_follows_the_tools_and_the_limits(plugin: &str, model: &str) {
    let skill = read(&format!("{plugin}/skills/write-notes/SKILL.md"));
    skill_names_the_bridges_tools(&skill);
    skill_describes_the_sections_and_the_numbers(plugin, model, &skill);
    skill_explains_the_notes_about_tests(plugin, &skill);
    skill_explains_the_notes_about_ci(plugin, &skill);
    // It sends the agent to the reference beside it, which exists.
    assert!(skill.contains("`pictures.md`"));
    assert!(
        repo()
            .join(plugin)
            .join("skills/write-notes/pictures.md")
            .is_file()
    );
}

/// Every tool, argument and answer of the bridge that the skill names is real.
fn skill_names_the_bridges_tools(skill: &str) {
    // Every tool it tells an agent to call is one the bridge has.
    let bridge = bridge_source();
    for tool in [
        "sync_wiki",
        "list_waiting_notes",
        "get_note_brief",
        "submit_note",
    ] {
        assert!(skill.contains(&format!("`{tool}`")), "{tool}");
        assert!(
            bridge.contains(&format!("async fn {tool}(")),
            "the bridge has no tool {tool}"
        );
    }
    // The arguments of those tools that the skill names.
    for argument in ["folder", "files", "limit", "claim", "base", "read", "model"] {
        assert!(skill.contains(&format!("`{argument}`")), "{argument}");
        assert!(
            bridge.contains(&format!("    {argument}: "))
                || bridge.contains(&format!("    pub(crate) {argument}: ")),
            "no tool takes {argument}"
        );
    }
    // The words of an answer that the skill tells an agent to act on.
    for answer in [
        "Not saved. Fix each of these",
        "Call get_note_brief again",
        "Call sync_wiki",
        "Not written",
        "STOP",
        // A note that a sync removed with what it described.
        "No such note",
    ] {
        assert!(skill.contains(answer), "the skill lacks `{answer}`");
        assert!(bridge.contains(answer), "the bridge never says `{answer}`");
    }
}

/// Each section an agent writes is described, and the numbers the skill states
/// are the ones the backend holds an agent to.
fn skill_describes_the_sections_and_the_numbers(plugin: &str, model: &str, skill: &str) {
    use NoteKind::*;
    // Each section an agent writes, of every kind of note, is described.
    for kind in [
        Flow,
        Concept,
        Pattern,
        Integration,
        Operations,
        Suite,
        Workflow,
    ] {
        for heading in kind.agent_sections() {
            assert!(
                skill.contains(&format!("| {heading} |")),
                "{kind:?}: the skill does not describe `{heading}`"
            );
        }
    }
    // The numbers it states are the ones the backend holds an agent to.
    use cl_wiki::explanations::{DEFAULT_LIMIT, MAX_LIMIT, MAX_SECTION_WORDS};
    assert!(skill.contains(&format!("At most {MAX_SECTION_WORDS} words in a section")));
    assert!(skill.contains("`claim` set to `true`"), "{plugin}");
    assert!(
        skill.contains(&format!("`model` set to `{model}`")),
        "{plugin}"
    );
    assert!(skill.contains(&format!("{DEFAULT_LIMIT} unless a number is given")));
    // A run may ask for more than one queue lists, or for every note: the
    // skill lists again in batches of the queue's size.
    assert!(skill.contains("a number, or `all`"), "{plugin}");
    assert!(
        skill.contains(&format!(
            "`list_waiting_notes` lists at most {MAX_LIMIT} notes at a time"
        )),
        "{plugin}"
    );
}

/// The sections about tests: when to write them, what they hold, what to
/// leave to the rules, and the note that waits for only one of them.
fn skill_explains_the_notes_about_tests(plugin: &str, skill: &str) {
    use NoteKind::*;
    // The sections about tests: when to write them, what they hold, what to
    // leave to the rules, and the note that waits for only one of them.
    assert_eq!(cl_vault::TESTS_SECTION, "What the tests protect");
    assert_eq!(
        Suite.agent_sections(),
        ["What it protects", "How it works", "Gotchas"]
    );
    let waiting_why = serde_json::to_value(cl_wiki::explanations::Why::Incomplete).unwrap();
    assert_eq!(waiting_why, "incomplete");
    for needle in [
        // The reason a note waits that lacks only the tests section.
        "`why` is `incomplete`",
        // The reason `behind` gives when a test file starts to reach the code.
        "now tests this code",
        // A note behind for a changed file: read it, check, send, name it.
        "Read each changed file the brief names, check every section that is yours, and send the corrected ones. Name every changed file you read in `read` in the submit, so that the sections you leave as they are stay valid.",
        // What the rules write, which the agent must not repeat.
        "`Tested by`",
        "`Tests of <unit>`",
        // The operations note about the tests.
        "### Notes about tests",
        "The `Testing` note** is an operations note",
        // Written in the same submit as the other sections, never left out.
        "write it in the same submit as the other sections",
        "Never leave it out when the brief lists it",
        // A note that waits as incomplete gets that section alone.
        "send that section alone",
        "Do not resend or rewrite the other sections",
        // A crate's tests are found through its suite notes.
        "read those notes with `read_note`",
        // The three sections of a suite note.
        "  - `What it protects`: the behaviour of the product",
        "  - `How it works`: how a test in the suite is set up",
        "  - `Gotchas`: what makes these tests fail for a reason other than a bug",
        "the counts and the list of files no test reaches",
        "No test reaches this code.",
        "No test file reaches this code within three steps.",
        "not a measured coverage figure",
    ] {
        assert!(
            skill.contains(needle),
            "{plugin}: the skill lacks `{needle}`"
        );
    }
}

/// The notes about CI: the three sections of a workflow note, the rule about
/// secrets, the file that does not parse, and the guide.
fn skill_explains_the_notes_about_ci(plugin: &str, skill: &str) {
    use NoteKind::*;
    // The notes about CI: the three sections of a workflow note, the rule
    // about secrets, the file that does not parse, and the guide.
    assert_eq!(
        Workflow.agent_sections(),
        ["What it checks", "When it fails", "Run it locally"]
    );
    for needle in [
        "### Notes about CI",
        "**A workflow note** (`CI Workflow (<file>)`) is about one file of `.github/workflows`",
        "  - `What it checks`: what the workflow guards",
        "  - `When it fails`: for each job or group of steps",
        "  - `Run it locally`: the commands of the workflow",
        "**Secrets and environment variables** are named, never valued",
        "Never write a value, a token, or a guess of one",
        "**A workflow note CodeLore could not read** says so in its `Jobs` section",
        "Say in `When it fails` that the file cannot be read",
        // Only the guidance for the guide holds this.
        "**`From Push to Release`** is an operations note",
        "a tag pushed before the checks are green",
        // The commands of `Run it locally`, and the secrets rule they follow.
        "in a `sh` code fence, copied from the file as written",
        "never resolve an expression of `env`, `secrets` or `vars`, leave it as written",
        "replace a literal credential that stands in a command by its name",
        "A command keeps an expression of `env`, `secrets` or `vars` as written",
        // What the sections hold and what the brief's sources are.
        "Do not list the jobs: `Jobs` has them.",
        "it is the brief's first source",
        "the local actions it uses (they are sources too)",
        // The guide's text is prose, and Dependabot is explained there.
        "`How it works` takes prose only, and a code block there is refused",
        "what Dependabot does when its configuration is among the sources",
    ] {
        assert!(
            skill.contains(needle),
            "{plugin}: the skill lacks `{needle}`"
        );
    }
    let generator = read("crates/cl-wiki/src/generate/notes.rs");
    assert_eq!(
        ci_part(&read(&format!("{CLAUDE}/skills/write-notes/SKILL.md"))),
        ci_part(&read(&format!("{CODEX}/skills/write-notes/SKILL.md"))),
        "the part `Notes about CI` differs between the plugins"
    );
    assert!(generator.contains("{test} now tests this code"));
    let facts = read("crates/cl-wiki/src/render/test_notes.rs");
    for sentence in [
        "No test reaches this code.",
        "No test file reaches this code within three steps.",
    ] {
        assert!(
            facts.contains(sentence),
            "the rules never write `{sentence}`"
        );
    }
}

/// The tools the skill `using-codelore` and the bridge's instructions name
/// are tools the bridge has, the skill names every lookup tool, and the
/// Claude Code copy says how to load deferred tools.
#[test]
fn using_codelore_skills_name_the_tools_the_bridge_has() {
    let bridge = bridge_source();
    let tools = [
        "get_overview",
        "get_architecture",
        "search_codebase",
        "get_answer",
        "read_note",
        "get_context",
        "get_symbol",
        "get_why",
        "list_decisions",
        "get_risk",
        "get_blast_radius",
        "get_dependency_path",
        "get_change_risk",
        "get_impacted_tests",
        "get_hotspots",
        "get_health",
        "get_dead_code",
        "get_coverage",
        "get_security_findings",
        "get_refactoring_plan",
        "get_contracts",
        "list_repos",
        "get_workspace",
        "sync_wiki",
        "open_project",
        "close_project",
        "get_feature_brief",
        "submit_features",
    ];
    for plugin in [CLAUDE, CODEX] {
        let skill = read(&format!("{plugin}/skills/using-codelore/SKILL.md"));
        assert_eq!(
            frontmatter(&skill, "name").as_deref(),
            Some("using-codelore"),
            "{plugin}"
        );
        assert!(
            frontmatter(&skill, "description").is_some_and(|d| !d.is_empty()),
            "{plugin}: no description"
        );
        for tool in tools {
            assert!(skill.contains(&format!("`{tool}`")), "{plugin}: {tool}");
            assert!(
                bridge.contains(&format!("async fn {tool}(")),
                "the bridge has no tool {tool}"
            );
        }
    }
    // Claude Code defers MCP tools; the skill says how to load them, with the
    // prefix the plugin's other texts use.
    let claude = read(&format!("{CLAUDE}/skills/using-codelore/SKILL.md"));
    assert!(claude.contains("`ToolSearch`") && claude.contains("`select:`"));
    assert!(claude.contains("mcp__plugin_codelore_codelore__"));
    assert!(claude.contains("`write-notes` skill") && claude.contains("`write-features` skill"));

    // The server's instructions name the groups they left out and point to
    // the skill; each tool they name exists.
    let start = bridge
        .find("const INSTRUCTIONS: &str = \"")
        .expect("the instructions");
    let end = bridge[start..].find("\";\n").expect("their end");
    let instructions = &bridge[start..start + end];
    for tool in [
        "get_blast_radius",
        "get_change_risk",
        "get_risk",
        "get_why",
        "list_decisions",
        "get_answer",
        "get_architecture",
        "get_dependency_path",
        "get_contracts",
        "get_workspace",
        "get_health",
        "get_hotspots",
        "get_dead_code",
        "get_coverage",
        "get_security_findings",
        "get_refactoring_plan",
        "get_symbol",
    ] {
        assert!(instructions.contains(tool), "the instructions lack {tool}");
        assert!(
            bridge.contains(&format!("async fn {tool}(")),
            "the bridge has no tool {tool}"
        );
    }
    assert!(instructions.contains("the using-codelore skill"));
}

#[test]
fn skills_stop_at_the_agents_refusal() {
    // The bridge's refusal and the skills use one phrase, so an agent that
    // reads the skill knows the refusal when it sees it.
    // A refusal for the session stops CodeLore for the session; one for a
    // repository a tool named stops it for that repository.
    let session = (
        "CodeLore is turned off for this project",
        cl_core::agents_off::refusal(Path::new("x")),
        "If a CodeLore tool answers that CodeLore is turned off for this project, stop using CodeLore's tools and the `codelore` command for the rest of this session.",
    );
    let repo = (
        "CodeLore is turned off for that repository",
        cl_core::agents_off::repo_refusal().to_string(),
        "If a CodeLore tool answers that CodeLore is turned off for that repository, do not call CodeLore tools for that repository again, and do not run the `codelore` command on it.",
    );
    for (phrase, said, _) in [&session, &repo] {
        assert!(said.starts_with(phrase), "the bridge never says `{phrase}`");
    }
    for skill in [
        format!("{CLAUDE}/skills/write-notes/SKILL.md"),
        format!("{CLAUDE}/skills/write-features/SKILL.md"),
        format!("{CODEX}/skills/write-features/SKILL.md"),
        format!("{CLAUDE}/agents/note-writer.md"),
        format!("{CLAUDE}/agents/feature-writer.md"),
        format!("{CLAUDE}/agents/proposal-reviewer.md"),
        format!("{CLAUDE}/skills/using-codelore/SKILL.md"),
        format!("{CODEX}/skills/write-notes/SKILL.md"),
        format!("{CODEX}/skills/using-codelore/SKILL.md"),
        format!("{CODEX}/skills/wiki-note-style/SKILL.md"),
        format!("{CODEX}/skills/review-proposals/SKILL.md"),
    ] {
        let text = read(&skill);
        for (phrase, _, line) in [&session, &repo] {
            assert!(line.contains(phrase), "`{line}` lacks `{phrase}`");
            assert!(text.contains(line), "{skill} lacks `{line}`");
        }
        // Without it an agent that reads the skill never tries the one tool
        // that answers in a kept folder.
        let line = format!("{} {}", session.2, cl_core::agents_off::EXCEPTION);
        assert!(text.contains(&line), "{skill} lacks `{line}`");
    }
}

#[test]
fn picture_reference_follows_the_library() {
    use cl_illustrate::{
        MAX_CALLOUT_TEXT, MAX_CALLOUTS, MAX_PICTURES, MAX_SOURCE, MAX_STEP_TEXT, MAX_STEP_TITLE,
        MAX_STEPS, MIN_STEPS, TONES,
    };
    let reference = read(&format!("{CLAUDE}/skills/write-notes/pictures.md"));
    let library = cl_illustrate::library();
    let mut components = 0;
    for name in library.names() {
        assert!(
            reference.contains(&format!("| `{name}` |")),
            "the reference does not list {name}"
        );
        components += 1;
    }
    assert!(reference.contains("## The four components"));
    assert_eq!(components, 4);
    for tone in TONES {
        assert!(reference.contains(&format!("`{tone}`")), "{tone}");
    }
    for limit in [
        format!("at most {MAX_PICTURES} pictures"),
        format!("at most {MAX_CALLOUTS} `Callout`s"),
        format!("{MIN_STEPS} to {MAX_STEPS} steps"),
        format!("title has at most {MAX_STEP_TITLE} characters, its text at most {MAX_STEP_TEXT}"),
        format!(
            "text has at most {MAX_CALLOUT_TEXT} characters, its title at most {MAX_STEP_TITLE}"
        ),
        format!("at most {MAX_SOURCE} bytes"),
    ] {
        assert!(reference.contains(&limit), "the reference lacks `{limit}`");
    }
    // An example that would be refused teaches the wrong thing.
    let examples = fenced(&reference, "openui");
    assert_eq!(examples.len(), 2);
    for example in examples {
        assert_eq!(
            cl_illustrate::review(&example),
            Vec::<String>::new(),
            "{example}"
        );
    }
}

#[test]
fn note_writer_agent_claims_and_names_its_model() {
    let agent = read(&format!("{CLAUDE}/agents/note-writer.md"));
    assert_eq!(frontmatter(&agent, "name").as_deref(), Some("note-writer"));
    assert_eq!(frontmatter(&agent, "model").as_deref(), Some("sonnet"));
    assert_eq!(frontmatter(&agent, "background").as_deref(), Some("true"));
    let tools = frontmatter(&agent, "tools").expect("tools");
    assert!(
        tools.contains("mcp__plugin_codelore_codelore__*"),
        "{tools}"
    );
    assert!(tools.contains("Skill"), "{tools}");
    assert!(agent.contains("codelore:write-notes"));
    assert!(agent.contains("`claim: true`"));
    assert!(agent.contains("`model: claude-code`"));
    // Several agents run at once for a large batch; each lists once.
    assert!(agent.contains("List once."));
    // A note that lacks only the section about its tests gets that alone.
    assert!(agent.contains("`why` is `incomplete`"));
    assert!(agent.contains("`What the tests protect` alone"));
    assert!(agent.contains("now tests this code"));
    // The briefing names the agent as the plugin namespaces it.
    let briefing = read("crates/cl-wiki/src/briefing.rs");
    assert!(briefing.contains("plugin_agent(\"note-writer\", legacy)"));
    assert_eq!(
        json("plugins/claude-code/.claude-plugin/plugin.json")["name"],
        cl_wiki::briefing::plugin_name(false)
    );
}

/// Each number of minutes `text` says a listed note is kept for.
fn kept_minutes(text: &str) -> Vec<u64> {
    let phrase = "kept for you for ";
    text.match_indices(phrase)
        .filter_map(|(at, _)| {
            let rest = &text[at + phrase.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if rest[digits.len()..].starts_with(" minutes") {
                digits.parse().ok()
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn batch_and_claim_texts_follow_the_backend() {
    use cl_core::CLAIM_MINUTES;
    use cl_wiki::explanations::MAX_LIMIT;
    // An auto-explain batch is the most a queue lists, not the skill's
    // default of a few.
    let batch = format!("`limit: {MAX_LIMIT}` and `claim: true`");
    for file in [
        format!("{CLAUDE}/agents/note-writer.md"),
        format!("{CODEX}/skills/write-notes/SKILL.md"),
    ] {
        assert!(read(&file).contains(&batch), "{file} lacks {batch}");
    }
    // Every text that says how long a listed note is kept says the backend's
    // period: the skills, the agent, and the bridge's `WaitingParams` and
    // tool description.
    for (file, at_least) in [
        (format!("{CLAUDE}/skills/write-notes/SKILL.md"), 1),
        (format!("{CODEX}/skills/write-notes/SKILL.md"), 1),
        (format!("{CLAUDE}/agents/note-writer.md"), 0),
        (BRIDGE.to_string(), 2),
    ] {
        let minutes = kept_minutes(&if file == BRIDGE {
            bridge_source()
        } else {
            read(&file)
        });
        assert!(minutes.len() >= at_least, "{file}: {minutes:?}");
        assert!(
            minutes.iter().all(|m| *m == CLAIM_MINUTES),
            "{file}: {minutes:?}"
        );
    }
}

#[test]
fn proposal_reviewer_agent_decides_through_the_review_tools() {
    let agent = read(&format!("{CLAUDE}/agents/proposal-reviewer.md"));
    assert_eq!(
        frontmatter(&agent, "name").as_deref(),
        Some("proposal-reviewer")
    );
    assert_eq!(frontmatter(&agent, "model").as_deref(), Some("sonnet"));
    assert_eq!(frontmatter(&agent, "background").as_deref(), Some("true"));
    assert!(
        frontmatter(&agent, "description")
            .unwrap()
            .contains("auto review is on")
    );
    // It reads and decides, and nothing else: no file is edited, no shell run.
    let tools = frontmatter(&agent, "tools").expect("tools");
    let tools: Vec<&str> = tools.split(',').map(str::trim).collect();
    for tool in ["Read", "Grep", "Glob"] {
        assert!(tools.contains(&tool), "{tools:?}");
    }
    for tool in [
        "get_proposals",
        "decide_proposal",
        "read_note",
        "get_context",
    ] {
        let name = format!("mcp__plugin_codelore_codelore__{tool}");
        assert!(tools.contains(&name.as_str()), "{name}: {tools:?}");
    }
    for forbidden in ["Edit", "Write", "Bash", "PowerShell", "NotebookEdit"] {
        assert!(!tools.contains(&forbidden), "{forbidden}: {tools:?}");
    }
    // The briefing names the agent as the plugin namespaces it.
    let briefing = read("crates/cl-wiki/src/briefing.rs");
    assert!(briefing.contains("plugin_agent(\"proposal-reviewer\", legacy)"));
    assert_eq!(
        json("plugins/claude-code/.claude-plugin/plugin.json")["name"],
        cl_wiki::briefing::plugin_name(false)
    );
    assert!(briefing.contains("`review-proposals`"));
}

#[test]
fn both_plugins_carry_the_review_policy_and_the_bridge_refusals() {
    let bridge = bridge_source();
    let off = "The user decides proposals: auto review is off. Leave them for the user.";
    let retire = "Deleting notes always waits for the user: hold this proposal with your reason.";
    for refusal in [off, retire] {
        assert!(
            bridge.contains(&format!("\"{refusal}\"")),
            "the bridge never says `{refusal}`"
        );
    }
    // Every tool the policy names is one the bridge has.
    for tool in ["get_proposals", "decide_proposal"] {
        assert!(
            bridge.contains(&format!("async fn {tool}(")),
            "the bridge has no tool {tool}"
        );
    }
    for file in [
        format!("{CLAUDE}/agents/proposal-reviewer.md"),
        format!("{CODEX}/skills/review-proposals/SKILL.md"),
    ] {
        let text = read(&file);
        for phrase in [
            "Never reject",
            "Always hold a retire proposal",
            "`get_proposals`",
            "`decide_proposal`",
            "N approved, M held",
            off,
            retire,
            // A held proposal is skipped, and the decision is signed with
            // the reviewer's own model id.
            "(held: skip)",
            "your own model id",
            "auto review (<model id>)",
        ] {
            assert!(text.contains(phrase), "{file} lacks `{phrase}`");
        }
        assert!(
            !text.contains("`claude-code`") && !text.contains("set to `codex`"),
            "{file} names a fixed model"
        );
    }
    // The agent that writes notes does not decide proposals.
    let writer = read(&format!("{CLAUDE}/agents/note-writer.md"));
    assert!(!writer.contains("decide_proposal"));
    for skill in [
        format!("{CLAUDE}/skills/write-notes/SKILL.md"),
        format!("{CODEX}/skills/write-notes/SKILL.md"),
    ] {
        assert!(read(&skill).contains("Never approve a proposal"), "{skill}");
    }
}
