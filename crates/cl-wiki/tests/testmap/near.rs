use super::*;

#[test]
fn the_nearest_test_files_are_the_ones_fewest_steps_away() {
    let (dir, index) = near_fixture();
    let map = testmap::test_map(dir.path(), &index).unwrap();

    // Tests of its own, and no test file.
    let own = nearest(&map, &["src/own.rs"]);
    assert_eq!(own.inline_tests, 2);
    assert!(own.files.is_empty() && own.hops.is_none() && own.reached);
    assert_eq!(own.commands, ["cargo test -p demo --lib own::"]);

    // A test file one step away and one two steps away: only the first
    // tier. The unit tests of `user.rs`, one step away, are no test file.
    let base = nearest(&map, &["src/base.rs"]);
    assert_eq!(base.inline_tests, 0);
    assert_eq!(base.files, ["tests/near.rs"]);
    assert_eq!((base.hops, base.more, base.reached), (Some(1), 0, true));
    assert_eq!(base.commands, ["cargo test -p demo --test near"]);

    // Three steps is near enough; four is not, though a test reaches it.
    let l1 = nearest(&map, &["src/l1.rs"]);
    assert_eq!(
        (l1.files.as_slice(), l1.hops),
        (&["tests/top.rs".to_string()][..], Some(3))
    );
    let deep = nearest(&map, &["src/deep.rs"]);
    assert!(deep.files.is_empty() && deep.hops.is_none() && deep.commands.is_empty());
    assert!(
        deep.reached,
        "a test reaches it, only farther than three steps"
    );

    // Nothing reaches it at all.
    let lonely = nearest(&map, &["src/lonely.rs"]);
    assert_eq!(lonely, testmap::NearTests::default());
    assert!(!lonely.reached);

    // Ten test files at one step: eight listed, two counted.
    let hub = nearest(&map, &["src/hub.rs"]);
    let listed: Vec<String> = (1..=8).map(|n| format!("tests/h{n:02}.rs")).collect();
    assert_eq!(hub.files, listed);
    assert_eq!((hub.more, hub.hops), (2, Some(1)));
    assert_eq!(hub.commands.len(), 8);
    assert_eq!(hub.commands[0], "cargo test -p demo --test h01");

    // Several files: the smallest step count over all of them, and the
    // inline tests of the files themselves first among the commands.
    let both = nearest(&map, &["src/deep.rs", "src/l3.rs"]);
    assert_eq!(
        (both.files.as_slice(), both.hops),
        (&["tests/top.rs".to_string()][..], Some(1))
    );
    let both = nearest(&map, &["src/own.rs", "src/base.rs"]);
    assert_eq!(both.inline_tests, 2);
    assert_eq!(both.files, ["tests/near.rs"]);
    assert_eq!(
        both.commands,
        [
            "cargo test -p demo --lib own::",
            "cargo test -p demo --test near"
        ]
    );
}

#[test]
fn unit_tests_in_a_file_of_their_own_are_near_when_no_other_test_file_is() {
    let demo = |manifest: &str, root: &str| {
        repo(&[
            ("Cargo.toml", manifest),
            (
                root,
                "mod panel;\nmod store;\npub mod tick;\n\n#[cfg(test)]\nmod tests;\n",
            ),
            (
                "src/store.rs",
                "pub struct Store {\n    n: u8,\n}\n\nimpl Store {\n    pub fn new() -> Self {\n        Self { n: crate::tick::tick() }\n    }\n}\n\n#[cfg(test)]\nmod tests;\n",
            ),
            (
                "src/store/tests.rs",
                "use super::*;\n\n#[test]\nfn makes() {\n    Store::new();\n}\n",
            ),
            (
                "src/panel.rs",
                "use crate::store::Store;\n\npub struct Panel {\n    store: Store,\n}\n\nimpl Panel {\n    pub fn open() -> Self {\n        Self { store: Store::new() }\n    }\n}\n",
            ),
            ("src/tick.rs", "pub fn tick() -> u8 {\n    1\n}\n"),
            (
                "src/tests.rs",
                "use crate::panel::Panel;\n\n#[test]\nfn opens() {\n    Panel::open();\n}\n",
            ),
            (
                "tests/tick.rs",
                "use demo::tick::tick;\n\n#[test]\nfn ticks() {\n    assert_eq!(tick(), 1);\n}\n",
            ),
        ])
    };
    for (manifest, root) in [
        ("[package]\nname = \"demo\"\n", "src/lib.rs"),
        (
            "[package]\nname = \"demo\"\n\n[lib]\npath = \"src/demo.rs\"\n",
            "src/demo.rs",
        ),
    ] {
        let (dir, index) = demo(manifest, root);
        let map = testmap::test_map(dir.path(), &index).unwrap();
        // The unit tests of the crate root use the panel: a test file, one
        // step away.
        let panel = nearest(&map, &["src/panel.rs"]);
        assert_eq!(panel.files, ["src/tests.rs"], "{root}");
        assert_eq!((panel.hops, panel.more), (Some(1), 0), "{root}");
        assert_eq!(
            panel.commands,
            ["cargo test -p demo --lib tests::"],
            "{root}"
        );
        // A file's own unit tests are not listed a second time: those of the
        // root are the nearest others.
        let store = nearest(&map, &["src/store.rs"]);
        assert_eq!(store.unit_files, ["src/store/tests.rs"], "{root}");
        assert_eq!(store.unit_file_tests, 1, "{root}");
        assert_eq!(store.files, ["src/tests.rs"], "{root}");
        // A file of `tests/` comes first, also when it is farther away.
        let tick = nearest(&map, &["src/tick.rs"]);
        assert_eq!(tick.files, ["tests/tick.rs"], "{root}");
        // The tests beside the root are its own, whatever its name is.
        let top = nearest(&map, &[root]);
        assert_eq!(top.unit_files, ["src/tests.rs"], "{root}");
        // Over both files the tests of one are the tests of both.
        let both = nearest(&map, &[root, "src/panel.rs"]);
        assert_eq!(both.unit_files, ["src/tests.rs"], "{root}");
        assert!(
            both.files.is_empty() && both.hops.is_none(),
            "{root}: {both:?}"
        );
    }
}

/// Twelve test files that import `a` from a barrel, which re-exports three
/// modules.
fn barrel_fixture() -> (tempfile::TempDir, Index) {
    let tests: Vec<(String, String)> = (1..=12)
        .map(|n| {
            (
                format!("tests/t{n:02}.test.ts"),
                format!(
                    "import {{ a }} from \"../src/index\";\n\ndescribe(\"t{n:02}\", () => {{\n  it(\"calls a\", () => {{\n    expect(a()).toBe(1);\n  }});\n}});\n"
                ),
            )
        })
        .collect();
    let mut files: Vec<(&str, &str)> = vec![
        (
            "package.json",
            "{ \"name\": \"barrel-demo\", \"version\": \"1.0.0\", \"private\": true }\n",
        ),
        (
            "src/a.ts",
            "export function a(): number {\n  return 1;\n}\n",
        ),
        (
            "src/b.ts",
            "export function b(): number {\n  return 2;\n}\n",
        ),
        (
            "src/c.ts",
            "export function c(): number {\n  return 3;\n}\n",
        ),
        (
            "src/index.ts",
            "export * from \"./a\";\nexport * from \"./b\";\nexport * from \"./c\";\n",
        ),
    ];
    files.extend(
        tests
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    repo(&files)
}

#[test]
fn a_file_many_tests_reach_through_a_barrel_names_eight_and_counts_all() {
    let (dir, index) = barrel_fixture();
    let map = testmap::test_map(dir.path(), &index).unwrap();
    assert_eq!(map.test_files.len(), 12);
    let file = |path: &str| {
        map.files
            .iter()
            .find(|f| f.path == path)
            .unwrap_or_else(|| panic!("{path} is no source file: {:?}", map.files))
    };
    let first_eight: Vec<String> = (1..=8).map(|n| format!("tests/t{n:02}.test.ts")).collect();

    // The barrel and the module the tests use are one step from every
    // test: all twelve are named.
    for path in ["src/index.ts", "src/a.ts"] {
        let used = file(path);
        assert_eq!(used.direct.len(), 12, "{path}");
        assert_eq!((used.indirect.len(), used.indirect_total), (0, 0), "{path}");
    }
    // A module the barrel only passes on is two steps from each: the first
    // eight by path are named and all twelve are counted. What the map keeps
    // for a file must not grow with the number of tests that reach it
    // through other files.
    for path in ["src/b.ts", "src/c.ts"] {
        let behind = file(path);
        assert!(behind.direct.is_empty(), "{behind:?}");
        assert_eq!(behind.indirect, first_eight, "{path}");
        assert_eq!(behind.indirect_total, 12, "{path}");
    }

    // The nearest test files of one such module, and of both: the same
    // twelve, not twenty-four.
    for files in [&["src/b.ts"][..], &["src/b.ts", "src/c.ts"][..]] {
        let near = nearest(&map, files);
        assert_eq!(near.files, first_eight, "{files:?}");
        assert_eq!((near.more, near.hops, near.reached), (4, Some(2), true));
    }
    let used = nearest(&map, &["src/a.ts", "src/b.ts"]);
    assert_eq!(
        (used.files, used.more, used.hops),
        (first_eight.clone(), 4, Some(1))
    );

    // The JSON holds the count beside the names.
    let json = serde_json::to_value(&map).unwrap();
    let b = json["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == "src/b.ts")
        .unwrap();
    assert_eq!(b["indirect"].as_array().unwrap().len(), 8);
    assert_eq!(b["indirect_total"], 12);
}

#[test]
fn check_notes_each_file_no_test_reaches() {
    let (dir, index) = fixture();
    let findings = cl_wiki::ci::check(dir.path(), &index).unwrap();
    let unreached: Vec<&cl_wiki::ci::CheckFinding> = findings
        .iter()
        .filter(|f| f.rule == "tests/unreached")
        .collect();
    assert_eq!(unreached.len(), 1, "{findings:?}");
    assert_eq!(unreached[0].file, "crates/lib/src/lonely.rs");
    assert_eq!(unreached[0].level, cl_wiki::ci::Level::Note);
    assert_eq!(unreached[0].line, 0);
    assert_eq!(unreached[0].message, "No test reaches this file.");
    // A note never fails the default gate.
    assert!(!cl_wiki::ci::fails(&findings, cl_wiki::ci::Level::Error));
}
