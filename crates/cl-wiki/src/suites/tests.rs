//! Unit tests of the suites: how test files group into notes.

use super::*;
use crate::testmap::{FileTests, TestCase};
use crate::units::Unit;
use cl_core::Language;
use cl_vault::{NoteEntry, NoteKind, Origin};

fn unit(name: &str, dir: &str, language: Language) -> Unit {
    Unit {
        name: name.into(),
        package: name.into(),
        slug: name.into(),
        dir: dir.into(),
        description: String::new(),
        deps: Vec::new(),
        has_lib: true,
        has_bin: false,
        language,
        manifests: Vec::new(),
        root: None,
        strip: 1,
        entries: Vec::new(),
        scripts: Vec::new(),
        tests: false,
        lock: None,
        pm: None,
    }
}

fn units(list: Vec<Unit>) -> Units {
    let mut units = Units::default();
    units.list = list;
    units
}

/// A test file kept apart from the code with `tests` tests.
fn file(path: &str, tests: usize) -> TestFile {
    test_file(path, tests, TestKind::Integration)
}

fn test_file(path: &str, tests: usize, kind: TestKind) -> TestFile {
    TestFile {
        path: path.into(),
        kind,
        tests: (0..tests)
            .map(|i| TestCase {
                name: format!("t{i}"),
                line: i as u32 + 1,
            })
            .collect(),
        command: String::new(),
        note: None,
    }
}

/// A map of `test_files`; `reached` holds a source file and the test
/// files that depend on it directly.
fn map(mut test_files: Vec<TestFile>, reached: &[(&str, &[&str])]) -> TestMap {
    test_files.sort_by(|a, b| a.path.cmp(&b.path));
    TestMap {
        tests_total: test_files.iter().map(|t| t.tests.len()).sum(),
        test_files,
        files: reached
            .iter()
            .map(|(path, direct)| FileTests {
                path: path.to_string(),
                unit_tests: 0,
                direct: direct.iter().map(|d| d.to_string()).collect(),
                indirect: Vec::new(),
                indirect_total: 0,
                nearest: None,
                nearest_units: None,
            })
            .collect(),
        untested: Vec::new(),
        lib_roots: Default::default(),
    }
}

/// Id, title and files of each suite.
fn summary(suites: &[Suite]) -> Vec<(&str, &str, Vec<&str>)> {
    suites
        .iter()
        .map(|s| {
            (
                s.id.as_str(),
                s.title.as_str(),
                s.files.iter().map(String::as_str).collect(),
            )
        })
        .collect()
}

/// No file beside the test files.
const NONE: [&str; 0] = [];

fn engine() -> Units {
    units(vec![unit("engine", "crates/engine", Language::Rust)])
}

#[test]
fn a_rust_unit_with_a_tests_folder_has_one_suite() {
    let map = map(
        vec![
            file("crates/engine/tests/book.rs", 3),
            file("crates/engine/tests/api.rs", 2),
            test_file("crates/engine/src/lib.rs", 5, TestKind::Unit),
        ],
        &[],
    );
    let found = suites(&map, &engine(), NONE);
    assert_eq!(
        summary(&found),
        [(
            "suite:dir:crates/engine/tests",
            "Tests of engine",
            vec!["crates/engine/tests/book.rs", "crates/engine/tests/api.rs"]
        )]
    );
    assert_eq!(found[0].tests, 5);
    assert_eq!(found[0].unit, 0);
    assert_eq!(found[0].place, Place::Folder("crates/engine/tests".into()));
}

#[test]
fn a_file_of_forty_tests_among_others_has_a_suite_of_its_own() {
    let map = map(
        vec![
            file("crates/engine/tests/book.rs", 3),
            file("crates/engine/tests/api.rs", 2),
            file("crates/engine/tests/big.rs", OWN_NOTE_TESTS),
        ],
        &[],
    );
    assert_eq!(OWN_NOTE_TESTS, 40);
    let found = suites(&map, &engine(), NONE);
    assert_eq!(
        summary(&found),
        [
            (
                "suite:dir:crates/engine/tests",
                "Tests of engine",
                vec!["crates/engine/tests/book.rs", "crates/engine/tests/api.rs"]
            ),
            (
                "suite:file:crates/engine/tests/big.rs",
                "Tests of engine (big.rs)",
                vec!["crates/engine/tests/big.rs"]
            ),
        ]
    );
    assert_eq!(found[1].tests, 40);
}

#[test]
fn a_test_target_split_into_module_files_keeps_its_suite() {
    // `api.rs` was split: it keeps the helpers and declares
    // `#[path = "api/<topic>.rs"] mod <topic>;`. No file holds forty
    // tests, and the root holds none at all.
    let map = map(
        vec![
            file("crates/engine/tests/book.rs", 3),
            file("crates/engine/tests/api/repos.rs", 25),
            file("crates/engine/tests/api/review.rs", 15),
            file("crates/engine/tests/api/deep/hooks.rs", 2),
            // Shared code of no target stays in the folder's suite.
            file("crates/engine/tests/common/mod.rs", 1),
        ],
        &[],
    );
    let paths = [
        "crates/engine/tests/api.rs",
        "crates/engine/tests/book.rs",
        "crates/engine/src/lib.rs",
    ];
    let found = suites(&map, &engine(), paths);
    assert_eq!(
        summary(&found),
        [
            (
                "suite:dir:crates/engine/tests",
                "Tests of engine",
                vec![
                    "crates/engine/tests/book.rs",
                    "crates/engine/tests/common/mod.rs"
                ]
            ),
            (
                "suite:file:crates/engine/tests/api.rs",
                "Tests of engine (api.rs)",
                vec![
                    "crates/engine/tests/api.rs",
                    "crates/engine/tests/api/repos.rs",
                    "crates/engine/tests/api/review.rs",
                    "crates/engine/tests/api/deep/hooks.rs"
                ]
            ),
        ]
    );
    assert_eq!(found[1].tests, 42);
    assert_eq!(
        found[1].place,
        Place::File("crates/engine/tests/api.rs".into())
    );
    // Every file of the target finds the target's suite.
    let ids: Vec<&str> = found.iter().map(|s| s.id.as_str()).collect();
    for path in &found[1].files {
        assert_eq!(
            suite_for(path, ids.iter().copied()),
            Some("suite:file:crates/engine/tests/api.rs"),
            "{path}"
        );
    }
    assert_eq!(
        suite_for("crates/engine/tests/common/mod.rs", ids.iter().copied()),
        Some("suite:dir:crates/engine/tests")
    );
}

#[test]
fn a_folder_with_a_main_file_is_one_target() {
    let map = map(
        vec![
            file("crates/engine/tests/book.rs", 3),
            file("crates/engine/tests/cli/main.rs", 20),
            file("crates/engine/tests/cli/args.rs", 20),
        ],
        &[],
    );
    let found = suites(&map, &engine(), NONE);
    assert_eq!(
        summary(&found)[1],
        (
            "suite:file:crates/engine/tests/cli/main.rs",
            "Tests of engine (main.rs)",
            vec![
                "crates/engine/tests/cli/main.rs",
                "crates/engine/tests/cli/args.rs"
            ]
        )
    );
    let ids = found.iter().map(|s| s.id.as_str());
    assert_eq!(
        suite_for("crates/engine/tests/cli/args.rs", ids),
        Some("suite:file:crates/engine/tests/cli/main.rs")
    );
}

#[test]
fn a_file_of_forty_tests_alone_in_its_folder_is_not_split() {
    let map = map(vec![file("crates/engine/tests/big.rs", 45)], &[]);
    assert_eq!(
        summary(&suites(&map, &engine(), NONE)),
        [(
            "suite:dir:crates/engine/tests",
            "Tests of engine",
            vec!["crates/engine/tests/big.rs"]
        )]
    );
}

#[test]
fn python_tests_outside_the_package_belong_to_the_package_they_test() {
    let units = units(vec![unit("app", "app", Language::Python)]);
    let map = map(
        vec![file("tests/test_core.py", 4), file("tests/test_io.py", 1)],
        &[
            ("app/core.py", &["tests/test_core.py"]),
            ("app/io.py", &["tests/test_io.py"]),
        ],
    );
    assert_eq!(
        summary(&suites(&map, &units, NONE)),
        [(
            "suite:dir:tests",
            "Tests of app",
            vec!["tests/test_core.py", "tests/test_io.py"]
        )]
    );
}

#[test]
fn go_tests_beside_the_code_form_the_loose_suite() {
    let svc = || units(vec![unit("svc", "", Language::Go)]);
    let beside = vec![file("store_test.go", 2), file("api/api_test.go", 3)];
    assert_eq!(
        summary(&suites(&map(beside.clone(), &[]), &svc(), NONE)),
        [(
            "suite:loose:",
            "Tests of svc",
            vec!["api/api_test.go", "store_test.go"]
        )]
    );
    // Beside a folder suite, the tests beside the code say so.
    let mut both = beside;
    both.push(file("e2e/flow_test.go", 1));
    assert_eq!(
        summary(&suites(&map(both, &[]), &svc(), NONE)),
        [
            ("suite:dir:e2e", "Tests of svc", vec!["e2e/flow_test.go"]),
            (
                "suite:loose:",
                "Tests of svc (beside the code)",
                vec!["api/api_test.go", "store_test.go"]
            ),
        ]
    );
}

#[test]
fn the_outermost_test_folder_holds_the_nested_ones() {
    let map = map(
        vec![
            file("crates/engine/tests/unit/book.rs", 2),
            file("crates/engine/tests/e2e/flow.rs", 1),
        ],
        &[],
    );
    assert_eq!(
        summary(&suites(&map, &engine(), NONE)),
        [(
            "suite:dir:crates/engine/tests",
            "Tests of engine",
            vec![
                "crates/engine/tests/unit/book.rs",
                "crates/engine/tests/e2e/flow.rs"
            ]
        )]
    );
}

#[test]
fn a_test_file_outside_every_unit_has_no_suite() {
    let map = map(vec![file("other/tests/x.rs", 2)], &[]);
    assert!(suites(&map, &engine(), NONE).is_empty());
}

#[test]
fn other_suites_of_a_unit_carry_a_suffix_and_titles_stay_put() {
    let web = unit("web", "web", Language::TypeScript);
    let files = vec![
        file("web/__tests__/a.test.ts", 5),
        file("web/e2e/b.spec.ts", 2),
        file("web/src/c.test.ts", 1),
    ];
    let alone = suites(&map(files.clone(), &[]), &units(vec![web.clone()]), NONE);
    let titles = |found: &[Suite]| -> Vec<(String, String)> {
        found
            .iter()
            .filter(|s| s.unit == 0)
            .map(|s| (s.id.clone(), s.title.clone()))
            .collect()
    };
    assert_eq!(
        titles(&alone),
        [
            ("suite:dir:web/__tests__".into(), "Tests of web".into()),
            ("suite:dir:web/e2e".into(), "Tests of web (e2e)".into()),
            (
                "suite:loose:web".into(),
                "Tests of web (beside the code)".into()
            ),
        ]
    );
    // A suite of another unit, with more tests, changes no title.
    let mut more = files;
    more.push(file("api/tests/big_test.ts", 30));
    let found = suites(
        &map(more, &[]),
        &units(vec![web, unit("api", "api", Language::TypeScript)]),
        NONE,
    );
    assert_eq!(titles(&found), titles(&alone));
    assert!(
        found
            .iter()
            .any(|s| s.id == "suite:dir:api/tests" && s.title == "Tests of api")
    );
}

#[test]
fn the_suite_of_a_file_is_its_own_then_its_folder_then_the_loose_one() {
    let ids = [
        "suite:loose:",
        "suite:loose:crates/e",
        "suite:dir:crates/e/tests",
        "suite:dir:crates/e/tests/deep",
        "suite:file:crates/e/tests/big.rs",
    ];
    let of = |path: &str| suite_for(path, ids.iter().copied());
    assert_eq!(
        of("crates/e/tests/big.rs"),
        Some("suite:file:crates/e/tests/big.rs")
    );
    assert_eq!(
        of("crates/e/tests/deep/x.rs"),
        Some("suite:dir:crates/e/tests/deep")
    );
    assert_eq!(of("crates/e/tests/a.rs"), Some("suite:dir:crates/e/tests"));
    // A folder named like a suite's folder is no part of it.
    assert_eq!(of("crates/e/testsuite/a.rs"), Some("suite:loose:crates/e"));
    assert_eq!(of("crates/e/src/a_test.go"), Some("suite:loose:crates/e"));
    assert_eq!(of("tools/x_test.go"), Some("suite:loose:"));
    assert_eq!(suite_for("a.rs", ["suite:dir:tests"]), None);
    // Notes of other kinds are no suites.
    assert_eq!(suite_for("src/a.rs", ["mod:src", "crate:x"]), None);
}

#[test]
fn scripts_and_notes_of_tests_are_found_by_a_whole_word_of_their_path() {
    let listed = map(vec![file("crates/engine/tests/book.rs", 1)], &[]);
    let paths = [
        "scripts/run-tests.ps1",
        "scripts/vm/Test-Package.ps1",
        "docs/qa_checklist.md",
        "docs/ReleaseQA.txt",
        "e2e/smoke.sh",
        "tools/E2ETests.cmd",
        "tests/fixtures/input.txt",
        // No whole word, or not a script or a note.
        "scripts/latest.ps1",
        "docs/contest.md",
        "docs/testing.md",
        "scripts/build.bat",
        "src/test_utils.py",
        // Listed by the test map.
        "crates/engine/tests/book.rs",
    ];
    assert_eq!(
        scripted_tests(paths, &listed),
        [
            "docs/ReleaseQA.txt",
            "docs/qa_checklist.md",
            "e2e/smoke.sh",
            "scripts/run-tests.ps1",
            "scripts/vm/Test-Package.ps1",
            "tests/fixtures/input.txt",
            "tools/E2ETests.cmd",
        ]
    );
    // At most ten, the first by path.
    let many: Vec<String> = (0..12).map(|i| format!("qa/step{i:02}.md")).collect();
    let found = scripted_tests(many.iter().map(String::as_str), &listed);
    assert_eq!(found.len(), MAX_SCRIPTED);
    assert_eq!(found[9], "qa/step09.md");
}

#[test]
fn the_configurations_of_test_runners_are_found_by_name() {
    let paths = [
        "web/jest.config.ts",
        "vitest.config.mts",
        "pytest.ini",
        "py/tox.ini",
        "conftest.py",
        "py/tests/conftest.py",
        "e2e/playwright.config.js",
        "cypress.config.ts",
        ".config/nextest.toml",
        "crates/x/.config/nextest.toml",
        "jest.setup.ts",
    ];
    assert_eq!(
        runner_configs(paths),
        [
            ".config/nextest.toml",
            "conftest.py",
            "cypress.config.ts",
            "e2e/playwright.config.js",
            "py/tox.ini",
            "pytest.ini",
            "vitest.config.mts",
            "web/jest.config.ts",
        ]
    );
}

#[test]
fn the_folder_of_a_unit_is_never_its_test_folder() {
    // A crate whose folder is named for tests keeps its `tests` folder.
    let testing = units(vec![unit("testing", "crates/testing", Language::Rust)]);
    let tests = map(vec![file("crates/testing/tests/a.rs", 2)], &[]);
    assert_eq!(
        summary(&suites(&tests, &testing, NONE)),
        [(
            "suite:dir:crates/testing/tests",
            "Tests of testing",
            vec!["crates/testing/tests/a.rs"]
        )]
    );
    // A package whose folder is `e2e` holds its tests beside its code.
    let e2e = units(vec![unit("e2e", "e2e", Language::TypeScript)]);
    let tests = map(
        vec![
            file("e2e/flow.spec.ts", 2),
            file("e2e/src/login.test.ts", 1),
        ],
        &[],
    );
    assert_eq!(
        summary(&suites(&tests, &e2e, NONE)),
        [(
            "suite:loose:e2e",
            "Tests of e2e",
            vec!["e2e/flow.spec.ts", "e2e/src/login.test.ts"]
        )]
    );
}

#[test]
fn units_whose_folders_share_a_prefix_keep_their_own_tests() {
    let both = units(vec![
        unit("eng", "crates/eng", Language::Rust),
        unit("engine", "crates/engine", Language::Rust),
    ]);
    let map = map(
        vec![
            file("crates/eng/tests/a.rs", 1),
            file("crates/engine/tests/b.rs", 2),
        ],
        &[],
    );
    let found = suites(&map, &both, NONE);
    assert_eq!(
        summary(&found),
        [
            (
                "suite:dir:crates/eng/tests",
                "Tests of eng",
                vec!["crates/eng/tests/a.rs"]
            ),
            (
                "suite:dir:crates/engine/tests",
                "Tests of engine",
                vec!["crates/engine/tests/b.rs"]
            ),
        ]
    );
    assert_eq!((found[0].unit, found[1].unit), (0, 1));
    let ids = found.iter().map(|s| s.id.as_str());
    assert_eq!(
        suite_for("crates/engine/tests/b.rs", ids),
        Some("suite:dir:crates/engine/tests")
    );
}

#[test]
fn a_path_with_backslashes_finds_its_suite() {
    let ids = ["suite:loose:crates/e", "suite:dir:crates/e/tests"];
    assert_eq!(
        suite_for("crates\\e\\tests\\a.rs", ids),
        Some("suite:dir:crates/e/tests")
    );
}

#[test]
fn a_test_file_beside_neither_tests_nor_its_unit_has_no_suite() {
    // `test_app.py` at the root reaches the package `app`, but stands
    // neither in a test folder nor in the package's folder.
    let app = units(vec![unit("app", "app", Language::Python)]);
    let map = map(
        vec![file("test_app.py", 3)],
        &[("app/core.py", &["test_app.py"])],
    );
    assert!(suites(&map, &app, NONE).is_empty());
}

#[test]
fn notes_of_a_nested_vault_are_no_scripted_tests() {
    let none = map(Vec::new(), &[]);
    let paths = [
        "obsidian/05-Operations/Test-Plan.md",
        "sub/wiki/.codelore/manifest.json",
        "sub/wiki/qa/Checklist.md",
        "qa/Checklist.md",
    ];
    assert_eq!(scripted_tests(paths, &none), ["qa/Checklist.md"]);
}

#[test]
fn notes_of_a_nested_vault_made_by_codewiki_are_no_scripted_tests() {
    let none = map(Vec::new(), &[]);
    let paths = [
        "sub/wiki/.codewiki/manifest.json",
        "sub/wiki/qa/Checklist.md",
        "qa/Checklist.md",
    ];
    assert_eq!(scripted_tests(paths, &none), ["qa/Checklist.md"]);
}

#[test]
fn a_plain_folder_named_obsidian_is_ordinary_content() {
    let none = map(Vec::new(), &[]);
    let paths = ["sub/obsidian/qa/Checklist.md", "tools/obsidian/test.sh"];
    assert_eq!(
        scripted_tests(paths, &none),
        ["sub/obsidian/qa/Checklist.md", "tools/obsidian/test.sh"]
    );
}

fn entry(id: &str, path: &str) -> NoteEntry {
    NoteEntry {
        id: id.into(),
        path: path.into(),
        kind: NoteKind::Suite,
        origin: Origin::Generated,
        sources: Vec::new(),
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

#[test]
fn test_files_are_named_by_the_note_of_their_suite() {
    let mut meta = VaultMeta::default();
    for (id, path) in [
        (
            "suite:dir:crates/engine/tests",
            "01-Core/engine/Tests of engine.md",
        ),
        ("crate:engine", "01-Core/engine/engine.md"),
    ] {
        meta.notes.insert(id.into(), entry(id, path));
    }
    let mut test_files = vec![
        file("crates/engine/tests/book.rs", 2),
        test_file("crates/engine/src/lib.rs", 3, TestKind::Unit),
    ];
    let mut impacted = vec![ImpactedTestFile {
        path: "crates/engine/tests/book.rs".into(),
        kind: TestKind::Integration,
        tests: Vec::new(),
        distance: 1,
        because: Vec::new(),
        command: String::new(),
        note: None,
    }];
    name_notes(&meta, &mut test_files, &mut impacted);
    assert_eq!(
        test_files[0].note.as_deref(),
        Some("01-Core/engine/Tests of engine.md")
    );
    // Inline tests are covered by the note of their code, not a suite.
    assert_eq!(test_files[1].note, None);
    assert_eq!(
        impacted[0].note.as_deref(),
        Some("01-Core/engine/Tests of engine.md")
    );
}

#[test]
fn the_unit_of_each_test_is_the_one_the_inverted_map_of_direct_sources_gives() {
    let units = units(vec![
        unit("app", "app", Language::Go),
        unit("core", "core", Language::Go),
        unit("web", "web", Language::TypeScript),
    ]);
    // A list three files of `core` share, one two `app` files share, lists
    // of their own, a tie between two units, and files of no unit.
    let shared_core: Arc<[String]> = ["e2e/a_test.go", "e2e/b_test.go", "e2e/tie_test.go"]
        .map(String::from)
        .into();
    let shared_app: Arc<[String]> = ["e2e/b_test.go", "e2e/tie_test.go", "e2e/c_test.go"]
        .map(String::from)
        .into();
    let own = |list: &[&str]| -> Arc<[String]> { list.iter().map(|t| t.to_string()).collect() };
    let source = |path: &str, direct: Arc<[String]>| FileTests {
        path: path.into(),
        unit_tests: 0,
        direct,
        indirect: Vec::new(),
        indirect_total: 0,
        nearest: None,
        nearest_units: None,
    };
    let shared = TestMap {
        tests_total: 0,
        test_files: [
            "app/in_test.go",
            "e2e/a_test.go",
            "e2e/b_test.go",
            "e2e/c_test.go",
            "e2e/d_test.go",
            "e2e/lone_test.go",
            "e2e/tie_test.go",
        ]
        .iter()
        .map(|p| file(p, 1))
        .collect(),
        files: vec![
            source("app/a.go", Arc::clone(&shared_app)),
            source("app/b.go", Arc::clone(&shared_app)),
            source("app/c.go", own(&["e2e/d_test.go", "app/in_test.go"])),
            source("core/x.go", Arc::clone(&shared_core)),
            source("core/y.go", Arc::clone(&shared_core)),
            source("core/z.go", Arc::clone(&shared_core)),
            source("loose/l.go", own(&["e2e/lone_test.go"])),
            source("web/w.ts", own(&["e2e/d_test.go", "e2e/tie_test.go"])),
            source("web/v.ts", own(&["e2e/d_test.go"])),
            // `e2e/c_test.go`: two files of `app`, two of `web`.
            source("web/s.ts", own(&["e2e/c_test.go"])),
            source("web/t.ts", own(&["e2e/c_test.go"])),
            source("web/u.ts", own(&[])),
        ],
        untested: Vec::new(),
        lib_roots: Default::default(),
    };
    // Read back, every file has a list of its own.
    let read_back: TestMap =
        serde_json::from_str(&serde_json::to_string(&shared).unwrap()).unwrap();
    assert!(!Arc::ptr_eq(
        &read_back.files[0].direct,
        &read_back.files[1].direct
    ));
    for map in [&shared, &read_back] {
        // The old way: each test file's direct sources, in the order of
        // the files, each counted by its unit.
        let mut reaches: HashMap<&str, Vec<&str>> = HashMap::new();
        for source in &map.files {
            for test in source.direct.iter() {
                reaches.entry(test).or_default().push(&source.path);
            }
        }
        let old_unit = |path: &str| -> Option<usize> {
            if let Some(unit) = unit_of_file(&units, path) {
                return Some(unit);
            }
            let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
            for file in reaches.get(path).map_or(&[][..], Vec::as_slice) {
                if let Some(unit) = unit_of_file(&units, file) {
                    *counts.entry(unit).or_default() += 1;
                }
            }
            counts
                .iter()
                .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0)))
                .map(|(unit, _)| *unit)
        };
        let counts = direct_units(map, &units);
        let chosen: Vec<Option<usize>> = map
            .test_files
            .iter()
            .map(|t| unit_of_test(&units, &t.path, counts.get(t.path.as_str())))
            .collect();
        let old: Vec<Option<usize>> = map.test_files.iter().map(|t| old_unit(&t.path)).collect();
        assert_eq!(chosen, old);
        // app/in_test.go, a, b, c, d, lone, tie.
        assert_eq!(
            chosen,
            [Some(0), Some(1), Some(1), Some(0), Some(2), None, Some(1)]
        );
    }
}
