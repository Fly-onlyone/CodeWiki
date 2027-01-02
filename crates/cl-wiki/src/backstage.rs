//! Behind the scenes: the folders of the wiki about code that is no part of
//! the product. Tests, benchmarks, examples and the tools of the maintainers
//! are code like any other to the scan, and stood between the features.
//!
//! The rule reads the paths of the files a note describes, in every language
//! the same way ([`is_backstage_path`]). A folder of `01-Core` is behind the
//! scenes when each note in it that describes code describes only such files;
//! a folder in which one note does not stays with the code, as a whole. A
//! note about tests of a unit says nothing either way and goes where its
//! folder goes, and so does the flow of a program.
//!
//! A tool of the maintainers often lies among the packages of the product. Of
//! the programs, and of them alone, the name is read too ([`is_tool`]).
//!
//! No rule gets every folder right: `eval_cli` looks like a product. A
//! person moves a folder in the app, and the choice is a line of
//! `.codelore/backstage.txt`, which is committed with the wiki, so that it
//! holds for everybody who reads it. No note moves: this says only where a
//! list shows it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use cl_core::{Error, Result};
use cl_vault::{NoteEntry, NoteKind, VaultMeta};

use crate::units::is_test_file;
use crate::zones::{ZONE_ARCHITECTURE, ZONE_CORE};

/// The file of a person's choices, beside the vault's manifest.
const SAVED: &str = "backstage.txt";
/// How a line of it starts: what the folder after it is.
const BEHIND: &str = "behind ";
const CODE: &str = "code ";

/// Folders, by name in lower case, whose files are never the product,
/// wherever they are. Test folders are `units::is_test_file`'s.
const ANYWHERE: [&str; 16] = [
    "bench",
    "benches",
    "benchmark",
    "benchmarks",
    "evals",
    "example",
    "examples",
    "sample",
    "samples",
    "fixture",
    "fixtures",
    "__fixtures__",
    "testdata",
    "mocks",
    "__mocks__",
    "cypress",
];
/// Folders that hold tools of the maintainers at the top of a repository.
/// Deeper down the same name is a part of the product: an agent's `tools`.
const AT_THE_TOP: [&str; 12] = [
    "tool",
    "tools",
    "tooling",
    "script",
    "scripts",
    "xtask",
    "hack",
    "ci",
    ".ci",
    ".github",
    ".gitlab",
    ".circleci",
];
/// How the name of a package ends, after `_`, `-` or `.`, when all of it is
/// such code: `editor_benchmarks`, `Core.Tests`, `grid-example`.
const ENDINGS: [&str; 13] = [
    "test",
    "tests",
    "unittests",
    "integrationtests",
    "bench",
    "benches",
    "benchmark",
    "benchmarks",
    "example",
    "examples",
    "sample",
    "samples",
    "fixtures",
];

/// What the name of a program ends with, before a `cli`, when the people who
/// build the product run it and not those who use it: `theme_importer`,
/// `eval_cli`.
const TOOLS: [&str; 14] = [
    "eval",
    "evals",
    "bench",
    "benchmark",
    "benchmarks",
    "importer",
    "preprocessor",
    "generator",
    "codegen",
    "metrics",
    "fuzz",
    "fuzzer",
    "linter",
    "xtask",
];

/// Whether the program `name` is a tool of the maintainers: by the end of its
/// name, or as the command line of one other package that is no program, as
/// `extension_cli` beside `extension`. `app` is the program a newcomer means;
/// what begins as it does (`shop-cli` beside `shop-app`) is the product's.
fn is_tool(name: &str, app: &str, units: &[&str], programs: &[&str]) -> bool {
    let words: Vec<&str> = name.split(['_', '-', '.']).collect();
    let (last, before) = match words.as_slice() {
        [before @ .., last] => (*last, before),
        [] => return false,
    };
    if last != "cli" {
        return TOOLS.contains(&last);
    }
    if before.last().is_some_and(|word| TOOLS.contains(word)) {
        return true;
    }
    let of = &name[..name.len() - last.len()];
    let of = of.trim_end_matches(['_', '-', '.']);
    !of.is_empty() && !app.starts_with(of) && units.contains(&of) && !programs.contains(&of)
}

/// Whether the file at the repository path `path` is a test, a benchmark, an
/// example, a fixture or a tool of the maintainers, by its path.
pub fn is_backstage_path(path: &str) -> bool {
    let Some((folders, _)) = path.rsplit_once('/') else {
        return is_test_file(path);
    };
    let lower = folders.to_lowercase();
    let names: Vec<&str> = lower.split('/').collect();
    AT_THE_TOP.contains(&names[0])
        || without_package(&names).iter().any(|folder| {
            ANYWHERE.contains(folder)
                || folder
                    .rsplit_once(['_', '-', '.'])
                    .is_some_and(|(name, end)| !name.is_empty() && ENDINGS.contains(&end))
        })
        || is_test_file(path)
        // Swift and C# write `Tests`.
        || is_test_file(&format!("{lower}{}", &path[folders.len()..]))
}

/// `folders` up to the package that Java and Kotlin spell out in folders: a
/// project starts as `com.example`, and its code is no example.
fn without_package<'a, 'f>(folders: &'f [&'a str]) -> &'f [&'a str] {
    let root = folders
        .windows(3)
        .position(|of| of[0] == "src" && matches!(of[2], "java" | "kotlin"))
        .map(|at| at + 3);
    let domain = || {
        folders
            .windows(2)
            .position(|of| matches!(of[0], "com" | "org" | "net") && of[1] == "example")
    };
    &folders[..root.or_else(domain).unwrap_or(folders.len())]
}

/// The folder a vault path is in.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Whether `folder` is `outer` or lies in it.
fn within(folder: &str, outer: &str) -> bool {
    folder
        .strip_prefix(outer)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// Which notes of a vault are behind the scenes.
pub struct Backstage {
    /// Folders of the vault the rule puts there.
    by_rule: BTreeSet<String>,
    /// Folders a person placed: `true` is behind the scenes.
    by_hand: BTreeMap<String, bool>,
    /// The folder of each unit's code in the repository, and the folder of
    /// its notes.
    units: Vec<(String, String)>,
}

/// What the rule reads of a note: of one in a vault, or of one a sync plans.
pub(crate) struct Seen<'a> {
    pub(crate) id: &'a str,
    pub(crate) path: &'a str,
    pub(crate) kind: NoteKind,
    /// The files it describes, without the tests that reach them.
    pub(crate) files: Vec<&'a str>,
}

/// How the id of the flow of a program starts; the unit's name follows.
const FLOW: &str = "flow:startup:";

impl Backstage {
    pub fn of(meta: &VaultMeta, vault: &Path) -> Self {
        let app = crate::query::leading_flow(vault);
        let notes = meta.notes.values().map(|entry| Seen {
            id: &entry.id,
            path: &entry.path,
            kind: entry.kind,
            // Tests that reach the code are among the files of its note.
            files: entry
                .sources
                .iter()
                .map(|source| source.path.as_str())
                .filter(|path| !entry.test_sources.iter().any(|test| test == path))
                .collect(),
        });
        Self::seen(notes, app.as_deref(), vault)
    }

    /// The same of the notes a sync plans, where `app` is the path of the flow
    /// that starts the app.
    pub(crate) fn seen<'a>(
        notes: impl Iterator<Item = Seen<'a>>,
        app: Option<&str>,
        vault: &Path,
    ) -> Self {
        // Folder of the vault -> whether all of it that says anything is
        // behind the scenes.
        let mut all: BTreeMap<&str, bool> = BTreeMap::new();
        let mut units = Vec::new();
        // The name of each unit with the folder of its notes, and the names
        // of those that are programs.
        let mut named: Vec<(&str, &str)> = Vec::new();
        let mut programs: Vec<&str> = Vec::new();
        let mut app_name = None;
        for note in notes {
            if let Some(name) = note.id.strip_prefix(FLOW) {
                programs.push(name);
                if app == Some(note.path) {
                    app_name = Some(name);
                }
            }
            let folder = folder_of(note.path);
            if !within(folder, ZONE_CORE) || folder == ZONE_CORE {
                continue;
            }
            if let Some(name) = note.id.strip_prefix("crate:")
                && let Some(manifest) = note.files.first()
            {
                units.push((folder_of(manifest).to_string(), folder.to_string()));
                named.push((name, folder));
            }
            if matches!(note.kind, NoteKind::Index | NoteKind::Suite) || note.files.is_empty() {
                continue;
            }
            let behind = note.files.iter().all(|file| is_backstage_path(file));
            // Its folder, and each folder around that one.
            let mut outer = folder;
            while outer != ZONE_CORE && !outer.is_empty() {
                *all.entry(outer).or_insert(true) &= behind;
                outer = folder_of(outer);
            }
        }
        // Without an app nothing tells the product's own programs apart.
        if let Some(app) = app_name {
            let names: Vec<&str> = named.iter().map(|(name, _)| *name).collect();
            for (name, folder) in &named {
                let program = *name != app && programs.contains(name);
                if program && is_tool(name, app, &names, &programs) {
                    all.insert(*folder, true);
                }
            }
        }
        Self {
            by_rule: all
                .into_iter()
                .filter(|(_, behind)| *behind)
                .map(|(folder, _)| folder.to_string())
                .collect(),
            by_hand: chosen(vault),
            units,
        }
    }

    /// Whether the folder of the vault is behind the scenes: what a person
    /// chose for it or for the nearest folder around it, else the rule.
    fn folder(&self, folder: &str) -> bool {
        self.by_hand
            .iter()
            .filter(|(chosen, _)| within(folder, chosen))
            .max_by_key(|(chosen, _)| chosen.len())
            .map_or_else(|| self.rule(folder), |(_, behind)| *behind)
    }

    fn rule(&self, folder: &str) -> bool {
        self.by_rule.iter().any(|outer| within(folder, outer))
    }

    pub fn holds(&self, entry: &NoteEntry) -> bool {
        let start = entry.sources.first().map(|source| source.path.as_str());
        self.hides(&entry.id, &entry.path, entry.kind, start)
    }

    /// [`Backstage::holds`] for the note `id` at the vault path `path`, whose
    /// first file is `start`.
    pub(crate) fn hides(&self, id: &str, path: &str, kind: NoteKind, start: Option<&str>) -> bool {
        let folder = folder_of(path);
        if within(folder, ZONE_CORE) {
            return folder != ZONE_CORE && self.folder(folder);
        }
        if kind != NoteKind::Flow || folder != ZONE_ARCHITECTURE {
            return false;
        }
        // The flow of a program goes with the program.
        let Some(start) = start else {
            return false;
        };
        // The flow of the packages starts at the first manifest.
        if id == "flow:crates" {
            return false;
        }
        self.units
            .iter()
            .filter(|(code, _)| code.is_empty() || within(folder_of(start), code))
            .max_by_key(|(code, _)| code.len())
            .map_or_else(
                || is_backstage_path(start),
                |(_, notes)| {
                    self.folder(notes) || (!self.placed(notes) && is_backstage_path(start))
                },
            )
    }

    /// The folder of the vault with the notes of the unit that holds the
    /// repository file `path`.
    pub(crate) fn unit_folder(&self, path: &str) -> Option<&str> {
        self.units
            .iter()
            .filter(|(code, _)| code.is_empty() || within(folder_of(path), code))
            .max_by_key(|(code, _)| code.len())
            .map(|(_, notes)| notes.as_str())
    }

    /// Whether a person placed `folder` or a folder around it.
    fn placed(&self, folder: &str) -> bool {
        self.by_hand.keys().any(|chosen| within(folder, chosen))
    }
}

fn file(vault: &Path) -> PathBuf {
    VaultMeta::dir(vault).join(SAVED)
}

/// The choices on file. A line that is none is left out.
fn chosen(vault: &Path) -> BTreeMap<String, bool> {
    let text = std::fs::read_to_string(file(vault)).unwrap_or_default();
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            let (folder, behind) = match line.strip_prefix(BEHIND) {
                Some(folder) => (folder, true),
                None => (line.strip_prefix(CODE)?, false),
            };
            Some((folder.trim().to_string(), behind))
        })
        .collect()
}

/// Put the folder `folder` of the vault, with all in it, behind the scenes
/// or back with the code. A choice the rule makes anyway leaves no line, so
/// that the rule goes on deciding when the code changes.
pub fn place(vault: &Path, folder: &str, behind: bool) -> Result<()> {
    let meta = VaultMeta::load(vault)?;
    let known = folder != ZONE_CORE
        && within(folder, ZONE_CORE)
        && meta
            .notes
            .values()
            .any(|entry| within(folder_of(&entry.path), folder));
    if !known {
        return Err(Error::not_found(format!(
            "folder '{folder}' of the code in the wiki"
        )));
    }
    let mut backstage = Backstage::of(&meta, vault);
    backstage
        .by_hand
        .retain(|chosen, _| !within(chosen, folder));
    // A folder of it may be there by the rule: coming back, it comes too.
    let inner = !behind
        && backstage
            .by_rule
            .iter()
            .any(|inner| within(inner, folder) && !backstage.placed(inner));
    if backstage.folder(folder) != behind || inner {
        backstage.by_hand.insert(folder.to_string(), behind);
    }
    let path = file(vault);
    if backstage.by_hand.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io(&path, e)),
            _ => Ok(()),
        };
    }
    let text: String = backstage
        .by_hand
        .iter()
        .map(|(folder, behind)| format!("{}{folder}\n", if *behind { BEHIND } else { CODE }))
        .collect();
    std::fs::write(&path, text).map_err(|e| Error::io(&path, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cl_vault::{Origin, SourceRef};

    #[test]
    fn the_rule_reads_paths_the_same_way_in_every_language() {
        for path in [
            // Rust
            "crates/editor_benchmarks/src/main.rs",
            "crates/grid/benches/draw.rs",
            "crates/agent/src/tools/evals/fixtures/a/before.rs",
            "tooling/xtask/src/main.rs",
            // Python
            "tests/test_api.py",
            "scripts/release.py",
            // TypeScript and JavaScript
            "web/src/__tests__/app.ts",
            "packages/grid-example/index.ts",
            "src/api.spec.ts",
            // Java and Kotlin
            "app/src/test/java/a/PriceTest.java",
            "app/src/test/kotlin/a/PriceSpec.kt",
            // C#
            "src/Core.Tests/PriceTests.cs",
            "src/Core.Benchmarks/Run.cs",
            // Go
            "internal/net/dial_test.go",
            "internal/net/testdata/main.go",
            // C and C++
            "libs/net/test/socket.cpp",
            "examples/echo.c",
            "Assets/Tests/Helper.cs",
            // No parser
            ".github/agent/jira.sh",
            "Tests/AppTests/ParserTests.swift",
            // An example is one in any package.
            "examples/shop/src/main/java/com/acme/Shop.java",
            "app/src/test/java/com/example/demo/Fixture.java",
        ] {
            assert!(is_backstage_path(path), "{path}");
        }
        for path in [
            "crates/agent/src/tools/edit.rs",
            "crates/language_tools/src/lib.rs",
            "src/scripts/menu.ts",
            "app/src/main/java/a/Price.java",
            // The package a new project starts with.
            "src/main/java/com/example/demo/service/Orders.java",
            "app/src/main/kotlin/com/example/app/ui/Home.kt",
            "src/com/example/demo/Orders.java",
            "latest/contest.py",
            "main.go",
            "src/Testing.Core/Run.cs",
        ] {
            assert!(!is_backstage_path(path), "{path}");
        }
    }

    fn entry(id: &str, path: &str, kind: NoteKind, sources: &[&str]) -> NoteEntry {
        NoteEntry {
            id: id.into(),
            path: path.into(),
            kind,
            origin: Origin::Generated,
            sources: sources
                .iter()
                .map(|path| SourceRef {
                    path: path.to_string(),
                    symbols: Vec::new(),
                    hash: String::new(),
                })
                .collect(),
            body_hash: String::new(),
            input_hash: String::new(),
            rejected_inputs: Vec::new(),
            commit: None,
            model: None,
            illustration: None,
            explained: None,
            behind: Vec::new(),
            cited: Vec::new(),
            gone: None,
            tested: false,
            test_sources: Vec::new(),
        }
    }

    /// An app with an agent, whose evals are in its folder, a benchmark and
    /// a program that measures models.
    fn vault() -> tempfile::TempDir {
        use NoteKind::{Concept, Flow, Index, Suite};
        let dir = tempfile::tempdir().unwrap();
        let mut meta = VaultMeta::default();
        for entry in [
            entry(
                "crate:agent",
                "01-Core/agent/agent.md",
                Concept,
                &["crates/agent/Cargo.toml", "crates/agent/src/lib.rs"],
            ),
            entry(
                "type:edit",
                "01-Core/agent/tools/Edit.md",
                Concept,
                &["crates/agent/src/tools/edit.rs"],
            ),
            entry(
                "type:before",
                "01-Core/agent/tools/evals/Before.md",
                Concept,
                &["crates/agent/src/tools/evals/before.rs"],
            ),
            entry(
                "index:evals",
                "01-Core/agent/tools/evals/_index.md",
                Index,
                &[],
            ),
            entry(
                "crate:grid_bench",
                "01-Core/grid_bench/grid_bench.md",
                Concept,
                &[
                    "crates/grid_bench/Cargo.toml",
                    "crates/grid_bench/src/main.rs",
                ],
            ),
            entry(
                "suite:x",
                "01-Core/grid_bench/Tests of grid_bench.md",
                Suite,
                &["crates/grid_bench/src/x.rs"],
            ),
            entry(
                "flow:start:grid_bench",
                "00-Architecture/grid_bench Startup Flow.md",
                Flow,
                &["crates/grid_bench/src/main.rs"],
            ),
            entry(
                "crate:eval_cli",
                "01-Core/eval_cli/eval_cli.md",
                Concept,
                &["crates/eval_cli/Cargo.toml"],
            ),
            entry(
                "flow:start:eval_cli",
                "00-Architecture/eval_cli Startup Flow.md",
                Flow,
                &["crates/eval_cli/src/main.rs"],
            ),
            entry(
                "flow:crates",
                "00-Architecture/Crate Dependency Flow.md",
                Flow,
                &["benches/Cargo.toml"],
            ),
        ] {
            meta.notes.insert(entry.id.clone(), entry);
        }
        meta.save(dir.path()).unwrap();
        dir
    }

    fn behind(vault: &Path) -> Vec<String> {
        let meta = VaultMeta::load(vault).unwrap();
        let backstage = Backstage::of(&meta, vault);
        meta.notes
            .values()
            .filter(|entry| backstage.holds(entry))
            .map(|entry| entry.path.rsplit('/').next().unwrap().to_string())
            .collect()
    }

    #[test]
    fn a_program_of_the_maintainers_is_known_by_its_name() {
        let units = [
            "edit_prediction",
            "extension",
            "extension_cli",
            "edit_prediction_cli",
            "collab",
            "install_cli",
            "shop",
        ];
        let programs = [
            "zed",
            "cli",
            "collab",
            "extension_cli",
            "edit_prediction_cli",
        ];
        let tool = |name| is_tool(name, "zed", &units, &programs);
        for name in [
            "docs_preprocessor",
            "theme_importer",
            "edit_prediction_metrics",
            "eval_cli",
            "extension_cli",
            "edit_prediction_cli",
            "schema-generator",
        ] {
            assert!(tool(name), "{name}");
        }
        for name in [
            "cli",
            "collab",
            "remote_server",
            "feather_tray",
            "metrics-server",
            "codelore-mcp",
            // The command line of a program, and of nothing here.
            "collab_cli",
            "billing-cli",
        ] {
            assert!(!tool(name), "{name}");
        }
        // The app of this product begins as its command line does.
        assert!(tool("shop-cli"));
        assert!(!is_tool("shop-cli", "shop-app", &units, &programs));
    }

    #[test]
    fn a_tool_goes_with_its_flow_and_a_library_called_like_one_stays() {
        let dir = vault();
        let mut meta = VaultMeta::load(dir.path()).unwrap();
        use NoteKind::{Concept, Flow};
        for (unit, program) in [("app", true), ("theme_importer", true), ("metrics", false)] {
            let note = format!("01-Core/{unit}/{unit}.md");
            let manifest = format!("crates/{unit}/Cargo.toml");
            let crate_ = entry(&format!("crate:{unit}"), &note, Concept, &[&manifest]);
            meta.notes.insert(crate_.id.clone(), crate_);
            if program {
                let flow = format!("00-Architecture/{unit} Startup Flow.md");
                let main = format!("crates/{unit}/src/main.rs");
                let flow = entry(&format!("flow:startup:{unit}"), &flow, Flow, &[&main]);
                meta.notes.insert(flow.id.clone(), flow);
            }
        }
        meta.save(dir.path()).unwrap();
        // Nobody knows yet which program is the app: no name is read.
        assert!(
            !behind(dir.path())
                .iter()
                .any(|n| n.contains("theme_importer"))
        );
        std::fs::create_dir_all(dir.path().join(ZONE_ARCHITECTURE)).unwrap();
        std::fs::write(
            dir.path().join("00-Architecture/_index.md"),
            "- [[app Startup Flow]] — starts it\n",
        )
        .unwrap();
        let behind = behind(dir.path());
        for note in ["theme_importer.md", "theme_importer Startup Flow.md"] {
            assert!(behind.contains(&note.to_string()), "{note}: {behind:?}");
        }
        for note in ["app.md", "app Startup Flow.md", "metrics.md"] {
            assert!(!behind.contains(&note.to_string()), "{note}");
        }
    }

    #[test]
    fn a_folder_goes_as_a_whole_with_its_tests_its_map_and_its_flow() {
        let dir = vault();
        let mut behind = behind(dir.path());
        behind.sort();
        assert_eq!(
            behind,
            [
                "Before.md",
                "Tests of grid_bench.md",
                "_index.md",
                "grid_bench Startup Flow.md",
                "grid_bench.md"
            ]
        );
    }

    #[test]
    fn a_person_moves_a_folder_there_and_back() {
        let dir = vault();
        let vault = dir.path();
        let saved = || std::fs::read_to_string(file(vault)).unwrap_or_default();
        let rule = behind(vault);

        place(vault, "01-Core/eval_cli", true).unwrap();
        assert_eq!(saved(), "behind 01-Core/eval_cli\n");
        let now = behind(vault);
        assert!(now.contains(&"eval_cli.md".to_string()));
        assert!(now.contains(&"eval_cli Startup Flow.md".to_string()));
        // Back again is what the rule says: no line is left, and no file.
        place(vault, "01-Core/eval_cli", false).unwrap();
        assert!(!file(vault).exists());
        assert_eq!(behind(vault), rule);

        // A benchmark that is the product, and a folder with one inside.
        place(vault, "01-Core/grid_bench", false).unwrap();
        assert!(!behind(vault).iter().any(|note| note.contains("grid")));
        place(vault, "01-Core/agent", true).unwrap();
        assert!(behind(vault).contains(&"Edit.md".to_string()));
        place(vault, "01-Core/agent", false).unwrap();
        assert!(!behind(vault).contains(&"Before.md".to_string()));
        assert_eq!(saved(), "code 01-Core/agent\ncode 01-Core/grid_bench\n");
        // Of a folder in it the nearer choice holds.
        place(vault, "01-Core/agent/tools/evals", true).unwrap();
        assert!(behind(vault).contains(&"Before.md".to_string()));
        assert!(!behind(vault).contains(&"Edit.md".to_string()));

        for folder in ["01-Core", "01-Core/nowhere", "04-Patterns", "../x", ""] {
            assert!(place(vault, folder, true).is_err(), "{folder}");
        }
    }
}
