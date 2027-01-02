//! The list of features in both plugins: the skill `write-features`, the agent
//! that runs it in the background, and the order of the briefing.

use cl_vault::Feature;

use super::*;

/// The value of the constant `name` in the checks of a submitted list.
fn limit(name: &str) -> usize {
    number("crates/cl-wiki/src/features/submit.rs", name)
}

fn number(file: &str, name: &str) -> usize {
    let source = read(file);
    let key = format!("const {name}: usize = ");
    let at = source
        .find(&key)
        .unwrap_or_else(|| panic!("{file} has no {name}"));
    let rest = &source[at + key.len()..];
    rest[..rest.find(';').unwrap()].parse().unwrap()
}

fn skills() -> [(&'static str, String); 2] {
    [CLAUDE, CODEX].map(|plugin| {
        (
            plugin,
            read(&format!("{plugin}/skills/write-features/SKILL.md")),
        )
    })
}

#[test]
fn the_skill_names_tools_arguments_and_answers_the_bridge_has() {
    let bridge = bridge_source();
    for (plugin, skill) in skills() {
        for tool in [
            "get_feature_brief",
            "submit_features",
            "read_note",
            "sync_wiki",
            "get_overview",
        ] {
            assert!(skill.contains(&format!("`{tool}`")), "{plugin}: {tool}");
            assert!(
                bridge.contains(&format!("async fn {tool}(")),
                "the bridge has no tool {tool}"
            );
        }
        for argument in [
            "folder", "base", "project", "features", "behind", "model", "icon", "members", "close",
            "does", "note", "says",
        ] {
            assert!(
                skill.contains(&format!("`{argument}`")),
                "{plugin}: {argument}"
            );
            assert!(
                bridge.contains(&format!("    pub(crate) {argument}: ")),
                "no tool takes {argument}"
            );
        }
        for answer in [
            "Saved",
            "Not saved. Fix each of these",
            "Call get_feature_brief again",
            "Not written",
        ] {
            assert!(
                skill.contains(&format!("   - `{answer}")),
                "{plugin}: {answer}"
            );
            assert!(bridge.contains(answer), "the bridge never says `{answer}`");
        }
        let model = if plugin == CLAUDE {
            "claude-code"
        } else {
            "codex"
        };
        assert!(
            skill.contains(&format!("`model` set to `{model}`")),
            "{plugin}"
        );
    }
    // The parts on how to write are the same for every agent.
    let how = |text: &str| text[text.find("## Choosing the features").unwrap()..].to_string();
    let [(_, claude), (_, codex)] = skills();
    assert_eq!(how(&claude), how(&codex));
}

#[test]
fn the_skill_states_the_limits_a_list_is_held_to() {
    for (plugin, skill) in skills() {
        for said in [
            format!(
                "{} to {} features, fewer only in a wiki with fewer than {} notes about code",
                limit("MIN_FEATURES"),
                limit("MAX_FEATURES"),
                limit("SMALL_WIKI")
            ),
            format!("at most {} characters, of letters", limit("MAX_NAME")),
            format!("one line of at most {} characters", limit("MAX_SENTENCE")),
            format!("notes on, at most {}.", limit("MAX_PARTS")),
            format!("- 2 to {} steps.", limit("MAX_STEPS")),
            format!("`close` names up to {} other features", limit("MAX_CLOSE")),
            "At most a tenth of the notes about code may be left over".to_string(),
        ] {
            assert!(skill.contains(&said), "{plugin}: the skill lacks `{said}`");
        }
    }
    // A list that is saved never orders its own update.
    assert_eq!(limit("MAX_NOT_PLACED"), 10);
    assert_eq!(
        number("crates/cl-wiki/src/briefing.rs", "MAX_NOT_PLACED"),
        limit("MAX_NOT_PLACED")
    );
}

/// An example that would be refused teaches the wrong thing.
#[test]
fn the_example_of_the_skill_keeps_its_limits() {
    for (plugin, skill) in skills() {
        let examples = fenced(&skill, "json");
        assert_eq!(examples.len(), 1, "{plugin}");
        let feature: Feature = serde_json::from_str(&examples[0]).unwrap();
        // Nothing of it is a field that CodeLore does not know.
        assert_eq!(
            serde_json::to_value(&feature).unwrap(),
            serde_json::from_str::<Value>(&examples[0]).unwrap(),
            "{plugin}"
        );
        assert!(cl_wiki::features::ICONS.contains(&feature.icon.as_str()));
        let steps = feature.steps.expect("steps");
        assert!((2..=limit("MAX_STEPS")).contains(&steps.list.len()));
        let names = feature
            .parts
            .iter()
            .map(|part| &part.name)
            .chain([&feature.name]);
        for name in names {
            assert!(name.chars().count() <= limit("MAX_NAME"), "{name}");
        }
        let sentences = feature
            .parts
            .iter()
            .map(|part| &part.says)
            .chain(steps.list.iter().flat_map(|step| [&step.does, &step.says]))
            .chain([&feature.says, &steps.title]);
        for says in sentences {
            assert!(says.chars().count() <= limit("MAX_SENTENCE"), "{says}");
            assert!(!says.contains(['`', '_', '[', '#']), "{says}");
        }
    }
}

#[test]
fn the_feature_writer_runs_the_skill_and_edits_no_file() {
    let agent = read(&format!("{CLAUDE}/agents/feature-writer.md"));
    assert_eq!(
        frontmatter(&agent, "name").as_deref(),
        Some("feature-writer")
    );
    assert_eq!(frontmatter(&agent, "model").as_deref(), Some("sonnet"));
    assert_eq!(frontmatter(&agent, "background").as_deref(), Some("true"));
    assert!(agent.contains("  - codelore:write-features\n"));
    assert!(agent.contains("`model: claude-code`"));
    let tools = frontmatter(&agent, "tools").expect("tools");
    let tools: Vec<&str> = tools.split(',').map(str::trim).collect();
    for tool in ["Read", "Grep", "Glob", "Skill"] {
        assert!(tools.contains(&tool), "{tools:?}");
    }
    let bridge = bridge_source();
    let prefix = "mcp__plugin_codelore_codelore__";
    for tool in [
        "get_feature_brief",
        "submit_features",
        "sync_wiki",
        "read_note",
    ] {
        let name = format!("{prefix}{tool}");
        assert!(tools.contains(&name.as_str()), "{name}: {tools:?}");
    }
    for tool in tools.iter().filter_map(|tool| tool.strip_prefix(prefix)) {
        assert!(
            bridge.contains(&format!("async fn {tool}(")),
            "the bridge has no tool {tool}"
        );
    }
    for forbidden in ["Edit", "Write", "Bash", "PowerShell", "NotebookEdit"] {
        assert!(!tools.contains(&forbidden), "{forbidden}: {tools:?}");
    }
    // The briefing names the agent and the skill as the plugins do. Only the
    // renamed plugin has them.
    let briefing = read("crates/cl-wiki/src/briefing.rs");
    assert!(briefing.contains("plugin_agent(\"feature-writer\", false)"));
    assert!(briefing.contains("`write-features`"));
}

/// Every text that says how many tools there are counts them all.
#[test]
fn the_plugins_count_the_tools_of_the_bridge() {
    let tools = bridge_source().matches("#[tool(").count();
    for (file, said) in [
        ("README.md", format!("It gives Claude {tools} tools:")),
        (
            "plugins/codex/README.md",
            format!("gives Codex the {tools} tools"),
        ),
        (
            "plugins/codex/.codex-plugin/plugin.json",
            format!("{tools} MCP tools"),
        ),
    ] {
        assert!(read(file).contains(&said), "{file} lacks `{said}`");
    }
    let readme = read("plugins/claude-code/README.md");
    let listed = readme
        .lines()
        .skip_while(|line| *line != "## Tools")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter(|line| line.starts_with("| `"))
        .count();
    assert_eq!(listed, tools, "the table of the Claude Code plugin");
}
