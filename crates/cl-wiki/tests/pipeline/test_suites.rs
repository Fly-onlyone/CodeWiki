use super::*;

/// The fixture with a chain of crates behind `engine`: `engine` uses
/// `util1`, which uses `util2`, and so on to `util4`. Only `engine` has tests.
fn chained_fixture() -> tempfile::TempDir {
    let dir = tested_fixture();
    let r = dir.path();
    let book = read(r, "crates/engine/src/book.rs");
    write(
        r,
        "crates/engine/src/book.rs",
        &format!("use util1::step;\n{book}\npub fn go() -> u64 {{ step() }}\n"),
    );
    write(
        r,
        "crates/engine/Cargo.toml",
        "[package]\nname = \"engine\"\ndescription = \"Order matching engine\"\n[dependencies]\nutil1 = { path = \"../util1\" }\n",
    );
    for n in 1..=4 {
        write(
            r,
            &format!("crates/util{n}/Cargo.toml"),
            &if n < 4 {
                format!(
                    "[package]\nname = \"util{n}\"\n[dependencies]\nutil{} = {{ path = \"../util{}\" }}\n",
                    n + 1,
                    n + 1
                )
            } else {
                format!("[package]\nname = \"util{n}\"\n")
            },
        );
        write(
            r,
            &format!("crates/util{n}/src/lib.rs"),
            &if n < 4 {
                format!(
                    "use util{}::step as next;\n\npub fn step() -> u64 {{ next() }}\n",
                    n + 1
                )
            } else {
                "pub fn step() -> u64 { 1 }\n".to_string()
            },
        );
    }
    let test = read(r, "crates/engine/tests/book.rs");
    write(
        r,
        "crates/engine/tests/book.rs",
        &format!("{test}\n#[test]\nfn goes() {{\n    let _ = engine::book::go();\n}}\n"),
    );
    dir
}

#[test]
fn a_crate_with_no_tests_of_its_own_says_how_near_the_tests_of_others_are() {
    let dir = chained_fixture();
    run(dir.path());
    let vault = dir.path().join("obsidian");
    let tested_by = |name: &str| {
        let note = read(&vault, &format!("01-Core/{name}/{name}.md"));
        section(&note, cl_vault::TESTED_BY_SECTION).to_string()
    };
    let near = "- [[Tests of engine]] — `crates/engine/tests/book.rs`\n\n```sh\ncargo test -p engine --test book\n```";
    // Within three steps: the tests are listed, and are sources of the note.
    for name in ["util1", "util2"] {
        assert_eq!(tested_by(name), near, "{name}");
        let entry = entry_of(dir.path(), &format!("01-Core/{name}/{name}.md"));
        assert!(entry.tested, "{name}");
        assert!(
            entry
                .sources
                .iter()
                .any(|s| s.path == "crates/engine/tests/book.rs"),
            "{name}: {:?}",
            entry.sources
        );
    }
    // Farther away the fixed sentence is the true one.
    for name in ["util3", "util4"] {
        assert_eq!(
            tested_by(name),
            "No test file reaches this code within three steps.",
            "{name}"
        );
        assert!(!entry_of(dir.path(), &format!("01-Core/{name}/{name}.md")).tested);
    }
    // Reached by no test at all.
    assert_eq!(tested_by("cli"), "No test reaches this code.");
}

#[test]
fn a_listed_file_of_examples_that_leaves_the_list_no_longer_makes_the_note_behind() {
    // The path rule of `units::is_test_file` knows no `examples` folder, the
    // test map does: only the recorded list tells what the note listed.
    let dir = tested_fixture();
    write(
        dir.path(),
        "crates/engine/examples/more.rs",
        "use engine::pricing::Price;\n\n#[test]\nfn more() {\n    let _ = Price::zero();\n}\n",
    );
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(
        entry
            .test_sources
            .contains(&"crates/engine/examples/more.rs".to_string()),
        "{:?}",
        entry.test_sources
    );
    explain(
        dir.path(),
        PRICING_MODULE,
        &[(cl_vault::TESTS_SECTION, PROTECTS)],
        "",
    );
    // It stops reaching the module, and is then edited.
    write(
        dir.path(),
        "crates/engine/examples/more.rs",
        "fn main() {}\n",
    );
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(!entry.test_sources.iter().any(|p| p.contains("examples")));
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    write(
        dir.path(),
        "crates/engine/examples/more.rs",
        "fn main() { let _ = 1; }\n",
    );
    run(dir.path());
    assert!(entry_of(dir.path(), PRICING_MODULE).behind.is_empty());
    fs::remove_file(dir.path().join("crates/engine/examples/more.rs")).unwrap();
    run(dir.path());
    assert!(entry_of(dir.path(), PRICING_MODULE).behind.is_empty());
}

#[test]
fn an_own_source_in_a_folder_named_testing_stays_a_reason_for_behind() {
    // Its path looks like a test file's; the note never listed it as one.
    let dir = tested_fixture();
    let root = dir.path();
    write(
        root,
        "crates/engine/src/testing/mod.rs",
        "//! Helpers.\n\npub fn helper() -> u64 { 1 }\n",
    );
    let lib = read(root, "crates/engine/src/lib.rs");
    write(
        root,
        "crates/engine/src/lib.rs",
        &format!("{lib}pub mod testing;\n"),
    );
    write(
        root,
        "crates/engine/tests/helpers.rs",
        "#[test]\nfn helps() {\n    let _ = engine::testing::helper();\n}\n",
    );
    run(root);
    let note = "01-Core/engine/Testing Module.md";
    let entry = entry_of(root, note);
    assert!(entry.tested, "{entry:?}");
    assert!(
        !entry
            .test_sources
            .contains(&"crates/engine/src/testing/mod.rs".to_string())
    );
    explain(root, note, &[("How it works", "Helpers for tests.")], "");
    write(
        root,
        "crates/engine/src/testing/mod.rs",
        "//! Helpers.\n\npub fn helper() -> u64 { 2 }\n",
    );
    run(root);
    assert_eq!(
        entry_of(root, note).behind,
        ["crates/engine/src/testing/mod.rs changed"]
    );
}

#[test]
fn the_testing_note_tells_how_to_run_the_tests_and_what_they_miss() {
    // A repository without tests has no such note.
    let plain = fixture();
    run(plain.path());
    assert!(!plain.path().join("obsidian").join(TESTING).exists());

    let dir = tested_fixture();
    write(
        dir.path(),
        "scripts/run-tests.ps1",
        "cargo test --workspace\n",
    );
    write(dir.path(), "scripts/build.ps1", "cargo build\n");
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let note = read(&vault, TESTING);
    assert!(
        note.starts_with("---\ntags: [operations]\n---\n\n# Testing\n\n> "),
        "{note}"
    );
    assert_eq!(
        section(&note, "Source"),
        "- `scripts/run-tests.ps1` — test script"
    );
    assert_eq!(
        section(&note, "How it works"),
        "```sh\ncargo test --workspace\n```\n\n```text\nFiles with tests: 4\nTests: 44\nSource files no test reaches: 2\ncrates/cli/src/main.rs\ncrates/engine/src/ledger.rs\n```"
    );
    assert_eq!(
        section(&note, "Depends on"),
        "- [[Tests of engine]] — 3 tests\n- [[Tests of engine (big.rs)]] — 40 tests"
    );
    assert!(
        note.contains("## See also\n\n- [[_index]]\n- [[Build and Test]]\n"),
        "{note}"
    );
    let entry = entry_of(dir.path(), TESTING);
    assert_eq!(entry.id, "ops:testing");
    assert_eq!(entry.kind, cl_vault::NoteKind::Operations);
    // The operations map and the home note name it.
    assert!(read(&vault, "05-Operations/_index.md").contains("[[Testing]]"));
    assert!(read(&vault, "_HOME.md").contains("Build and Test, Testing."));
}

/// The entry of the note with `id`.
fn entry_by_id(root: &Path, id: &str) -> cl_vault::NoteEntry {
    let meta = VaultMeta::load(&root.join("obsidian")).unwrap();
    meta.notes
        .get(id)
        .unwrap_or_else(|| panic!("no note {id} in {:?}", meta.notes.keys()))
        .clone()
}

#[test]
fn a_python_package_with_a_tests_folder_has_one_suite() {
    let (_dir, root) = named_repo(
        "shop",
        &[
            ("pyproject.toml", "[project]\nname = \"shop\"\n"),
            ("shop/__init__.py", ""),
            (
                "shop/cart.py",
                "\"\"\"The shopping cart.\"\"\"\n\n\nclass Cart:\n    \"\"\"Items a customer picked.\"\"\"\n\n    def add(self, item):\n        pass\n\n\ndef total(cart):\n    return 0\n\n\ndef empty():\n    return Cart()\n",
            ),
            (
                "tests/test_cart.py",
                "from shop.cart import Cart, total\n\n\ndef test_total():\n    assert total(Cart()) == 0\n\n\ndef test_add():\n    Cart().add(1)\n",
            ),
        ],
    );
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    let suites: Vec<&str> = meta
        .notes
        .values()
        .filter(|e| e.kind == cl_vault::NoteKind::Suite)
        .map(|e| e.path.as_str())
        .collect();
    assert_eq!(suites, ["01-Core/shop/Tests of shop.md"]);
    assert_eq!(entry_by_id(&root, "suite:dir:tests").path, suites[0]);
    let suite = read(&vault, suites[0]);
    assert!(
        suite.contains("- `tests/test_cart.py` — 2 tests: `test_total`, `test_add`."),
        "{suite}"
    );

    let module = entry_by_id(&root, "mod:shop::cart");
    let note = read(&vault, &module.path);
    let tested = section(&note, cl_vault::TESTED_BY_SECTION);
    assert!(
        tested.starts_with("- [[Tests of shop]] — `tests/test_cart.py`\n\n```sh\n"),
        "{note}"
    );
    assert!(module.tested);
}

/// The `Tests` section of the only suite note of a Python package whose
/// `tests/` folder holds `count` test files.
fn tests_section_of_suite_with(count: usize) -> String {
    let cart = "\"\"\"The shopping cart.\"\"\"\n\n\ndef total(cart):\n    return 0\n";
    let owned: Vec<(String, String)> = (0..count)
        .map(|i| {
            (
                format!("tests/test_cart_{i:03}.py"),
                format!("from shop.cart import total\n\n\ndef test_total_{i}():\n    assert total(None) == 0\n"),
            )
        })
        .collect();
    let mut files: Vec<(&str, &str)> = vec![
        ("pyproject.toml", "[project]\nname = \"shop\"\n"),
        ("shop/__init__.py", ""),
        ("shop/cart.py", cart),
    ];
    files.extend(owned.iter().map(|(p, t)| (p.as_str(), t.as_str())));
    let (_dir, root) = named_repo("shop", &files);
    run_settled(&root);
    let vault = root.join("obsidian");
    let suite = read(&vault, "01-Core/shop/Tests of shop.md");
    assert!(
        suite.contains(&format!(": {count} files, {count} tests.\n")),
        "{suite}"
    );
    section(&suite, "Tests").to_string()
}

#[test]
fn a_suite_note_lists_at_most_the_listed_file_cap_of_files() {
    let cap = 40;
    let tests = tests_section_of_suite_with(cap + 2);
    let lines: Vec<&str> = tests.lines().collect();
    assert_eq!(lines.len(), cap + 1, "{tests}");
    assert!(lines[..cap].iter().all(|l| l.starts_with("- `tests/")));
    assert_eq!(lines[cap], "- and 2 more");
}

#[test]
fn a_suite_note_at_the_listed_file_cap_has_no_more_line() {
    let tests = tests_section_of_suite_with(40);
    assert_eq!(tests.lines().count(), 40, "{tests}");
    assert!(!tests.contains("more"), "{tests}");
}

fn go_service(extra: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf) {
    let mut files = vec![
        ("go.mod", "module example.com/svc\n\ngo 1.22\n"),
        (
            "store.go",
            "package svc\n\n// Store keeps values.\ntype Store struct{ values map[string]string }\n\n// Put keeps a value.\nfunc (s *Store) Put(k, v string) { s.values[k] = v }\n\n// Get reads a value.\nfunc (s *Store) Get(k string) string { return s.values[k] }\n\n// New makes a store.\nfunc New() *Store { return &Store{values: map[string]string{}} }\n",
        ),
        (
            "store_test.go",
            "package svc\n\nimport \"testing\"\n\nfunc TestPut(t *testing.T) {\n\tNew().Put(\"a\", \"b\")\n}\n\nfunc TestGet(t *testing.T) {\n\t_ = New().Get(\"a\")\n}\n",
        ),
    ];
    files.extend_from_slice(extra);
    named_repo("svc", &files)
}

/// The title of the note of the only unit of a repository.
fn unit_title(root: &Path) -> String {
    let meta = VaultMeta::load(&root.join("obsidian")).unwrap();
    let unit = meta
        .notes
        .values()
        .find(|e| e.id.starts_with("crate:"))
        .unwrap();
    let file = unit.path.rsplit('/').next().unwrap();
    file.trim_end_matches(".md").to_string()
}

#[test]
fn go_tests_beside_the_code_get_a_suite_note() {
    let (_dir, root) = go_service(&[]);
    run_settled(&root);
    let unit = unit_title(&root);
    let loose = entry_by_id(&root, "suite:loose:");
    assert!(
        loose.path.ends_with(&format!("/Tests of {unit}.md")),
        "{}",
        loose.path
    );

    // Beside a folder of tests, the tests beside the code say where they are.
    let (_dir, root) = go_service(&[(
        "e2e/flow_test.go",
        "package e2e\n\nimport (\n\t\"testing\"\n\n\t\"example.com/svc\"\n)\n\nfunc TestFlow(t *testing.T) {\n\tsvc.New().Put(\"a\", \"b\")\n}\n",
    )]);
    run_settled(&root);
    let unit = unit_title(&root);
    let loose = entry_by_id(&root, "suite:loose:");
    assert!(
        loose
            .path
            .ends_with(&format!("/Tests of {unit} (beside the code).md")),
        "{}",
        loose.path
    );
    let folder = entry_by_id(&root, "suite:dir:e2e");
    assert!(
        folder.path.ends_with(&format!("/Tests of {unit}.md")),
        "{}",
        folder.path
    );
}

#[test]
fn line_ends_change_no_test_fact() {
    let source = tested_fixture();
    let notes: Vec<_> = ["\n", "\r\n"]
        .iter()
        .map(|ending| {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("repo");
            copy_with_line_ends(source.path(), &root, ending);
            run(&root);
            (dir, notes_of(&root))
        })
        .collect();
    assert!(notes[0].1.contains_key(SUITE));
    assert_eq!(notes[0].1, notes[1].1);
}

#[test]
fn a_second_sync_of_a_tested_repository_writes_nothing() {
    let dir = tested_fixture();
    let first = run(dir.path());
    let before = notes_of(dir.path());
    let second = run(dir.path());
    assert!(
        second.written.is_empty()
            && second.merged.is_empty()
            && second.proposed.is_empty()
            && second.behind.is_empty(),
        "{second:?}"
    );
    assert_eq!(second.kept, first.written.len());
    assert_eq!(notes_of(dir.path()), before);
    assert!(
        proposal::list(&dir.path().join("obsidian"))
            .unwrap()
            .is_empty()
    );
    // The rendering of test facts refreshed every note once, and the
    // product's new name, CodeLore, once more.
    assert_eq!(cl_wiki::TEMPLATE_VERSION, 4);
    let meta = VaultMeta::load(&dir.path().join("obsidian")).unwrap();
    assert_eq!(meta.manifest.template_version, 4);
}

const BIG: &str = "01-Core/engine/Tests of engine (big.rs).md";

const BIG_PROTECTS: &str = "The forty tests pin the zero price from every side.";

/// The tested fixture as a git repository, its suite of `big.rs` explained
/// and everything committed.
fn explained_big_suite() -> tempfile::TempDir {
    let dir = tested_fixture();
    run(dir.path());
    explain(dir.path(), BIG, &[("What it protects", BIG_PROTECTS)], "");
    git(dir.path(), &["init", "-q", "-b", "main"]);
    commit_all(dir.path(), "code and wiki");
    dir
}

#[test]
fn a_test_target_split_into_module_files_keeps_its_suite_note() {
    let dir = explained_big_suite();
    let vault = dir.path().join("obsidian");
    let before = entry_of(dir.path(), BIG);
    assert_eq!(before.id, "suite:file:crates/engine/tests/big.rs");

    // `big.rs` keeps no test and declares its parts, as cargo builds them:
    // one test target, `--test big`, of three files.
    let part = |from: usize| -> String {
        let tests: String = (from..from + 20)
            .map(|i| format!("#[test]\nfn zero_{i}() {{\n    let _ = Price::zero();\n}}\n\n"))
            .collect();
        format!("use engine::pricing::Price;\n\n{tests}")
    };
    write(
        dir.path(),
        "crates/engine/tests/big.rs",
        "//! The big suite.\n\n#[path = \"big/low.rs\"]\nmod low;\n#[path = \"big/high.rs\"]\nmod high;\n",
    );
    write(dir.path(), "crates/engine/tests/big/low.rs", &part(0));
    write(dir.path(), "crates/engine/tests/big/high.rs", &part(20));
    commit_all(dir.path(), "split the big suite");

    let report = run(dir.path());
    assert!(report.removed.is_empty(), "{report:?}");
    assert!(report.kept_gone.is_empty(), "{report:?}");
    let after = entry_of(dir.path(), BIG);
    assert_eq!(after.id, before.id);
    assert_eq!(after.path, BIG);
    assert!(after.explained.is_some());
    assert_eq!(after.gone, None);
    let note = read(&vault, BIG);
    assert!(note.contains(BIG_PROTECTS), "{note}");
    assert!(
        note.contains(
            "in `crates/engine/tests/big.rs` and the files it holds as modules: 3 files, 40 tests."
        ),
        "{note}"
    );
    assert!(
        note.contains("`crates/engine/tests/big/low.rs` — 20 tests"),
        "{note}"
    );
    assert!(
        note.contains("Run: `cargo test -p engine --test big`."),
        "{note}"
    );
    // The suite of the crate keeps the other files only.
    let suite = read(&vault, SUITE);
    assert!(!suite.contains("big/low.rs"), "{suite}");
    let sources: Vec<&str> = after.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(sources[0], "crates/engine/tests/big.rs");
    assert!(sources.contains(&"crates/engine/tests/big/high.rs"));
}

#[test]
fn an_explained_note_the_plan_drops_waits_in_a_retire_proposal() {
    let dir = explained_big_suite();
    let vault = dir.path().join("obsidian");
    // With one test less `big.rs` joins the suite of its folder: the plan
    // drops its note, while the code it describes still exists.
    let many: String = (0..39)
        .map(|i| format!("#[test]\nfn zero_{i}() {{\n    let _ = Price::zero();\n}}\n\n"))
        .collect();
    write(
        dir.path(),
        "crates/engine/tests/big.rs",
        &format!("use engine::pricing::Price;\n\n{many}"),
    );
    commit_all(dir.path(), "one test less");
    let explained = read(&vault, BIG);

    let report = run(dir.path());
    assert!(!report.removed.iter().any(|p| p == BIG), "{report:?}");
    assert_eq!(read(&vault, BIG), explained);
    assert_eq!(kept_gone(&report), [(BIG, cl_vault::Gone::Pending)]);
    assert!(
        report
            .summary
            .iter()
            .any(|line| line.contains("explained by an agent") && line.contains(BIG)),
        "{:?}",
        report.summary
    );
    assert_eq!(
        entry_of(dir.path(), BIG).gone,
        Some(cl_vault::Gone::Pending)
    );
    let retire: Vec<proposal::Proposal> = proposal::list(&vault)
        .unwrap()
        .into_iter()
        .filter(|p| p.kind == cl_vault::ProposalKind::Retire)
        .collect();
    assert_eq!(retire.len(), 1, "{retire:?}");
    assert_eq!(retire[0].status, ProposalStatus::Pending);
    assert_eq!(retire[0].retire.len(), 1);
    assert_eq!(retire[0].retire[0].path, BIG);
    assert!(retire[0].retire[0].cited.is_empty());
    let text = proposal::proposed_text(&vault, &retire[0].id).unwrap();
    assert!(
        text.contains("the wiki has no note for what it describes any more"),
        "{text}"
    );

    // The next sync finds the same and queues nothing new.
    run(dir.path());
    assert_eq!(proposal::list(&vault).unwrap().len(), 1);
    assert!(vault.join(BIG).exists());
}

/// Give the package `engine` the name `matcher` where it is: its manifest and
/// the code that uses it change, and no file moves.
fn rename_engine_to_matcher(root: &Path) {
    write(
        root,
        "crates/engine/Cargo.toml",
        "[package]\nname = \"matcher\"\ndescription = \"Order matching engine\"\n",
    );
    write(
        root,
        "crates/cli/Cargo.toml",
        "[package]\nname = \"cli\"\n[dependencies]\nmatcher = { path = \"../engine\" }\n",
    );
    for file in [
        "crates/cli/src/main.rs",
        "crates/engine/tests/book.rs",
        "crates/engine/tests/pricing.rs",
        "crates/engine/tests/big.rs",
    ] {
        let text = read(root, file).replace("engine::", "matcher::");
        write(root, file, &text);
    }
}

const MATCHER_SUITE: &str = "01-Core/matcher/Tests of matcher.md";
const MATCHER_BIG: &str = "01-Core/matcher/Tests of matcher (big.rs).md";
const MATCHER_PRICE: &str = "01-Core/matcher/Price.md";

/// The suites of the renamed package have its name, in the file and in the
/// heading, with what an agent wrote, and so has the agent's link to one.
fn assert_suites_named_after_matcher(root: &Path, report: &Report) {
    let vault = root.join("obsidian");
    assert!(
        read(&vault, MATCHER_SUITE).contains("# Tests of matcher\n"),
        "{report:?}"
    );
    let big = read(&vault, MATCHER_BIG);
    assert!(
        big.contains("# Tests of matcher (big.rs)\n") && big.contains(BIG_PROTECTS),
        "{big}"
    );
    let price = read(&vault, MATCHER_PRICE);
    assert!(price.contains("[[Tests of matcher (big.rs)]]"), "{price}");
    let old: Vec<String> = notes_of(root)
        .into_iter()
        .filter(|(path, text)| path.contains("Tests of engine") || text.contains("Tests of engine"))
        .map(|(path, _)| path)
        .collect();
    assert!(old.is_empty(), "{old:?}");
    assert_eq!(report.link_rate, 1.0, "{report:?}");

    let again = run(root);
    assert!(
        again.written.is_empty()
            && again.merged.is_empty()
            && again.moved.is_empty()
            && again.removed.is_empty(),
        "{again:?}"
    );
}

/// The tested fixture with the suite of `big.rs` explained and linked in the
/// explanation of `Price`.
fn linked_big_suite() -> tempfile::TempDir {
    let dir = tested_fixture();
    run(dir.path());
    explain(dir.path(), BIG, &[("What it protects", BIG_PROTECTS)], "");
    let works = format!("{PRICE_WORKS} See [[Tests of engine (big.rs)]].");
    explain(dir.path(), PRICE, &[("How it works", &works)], "");
    dir
}

/// A note keeps its name when only its planned title changes, but the name of
/// a suite is the name of its package: after a rename it named a package
/// that is no more.
#[test]
fn a_suite_takes_the_new_name_of_its_renamed_package() {
    let dir = linked_big_suite();
    rename_engine_to_matcher(dir.path());
    let report = run(dir.path());
    assert!(
        report.moved.contains(&cl_wiki::Moved {
            from: BIG.into(),
            to: MATCHER_BIG.into()
        }),
        "{report:?}"
    );
    assert_suites_named_after_matcher(dir.path(), &report);
}

/// An older CodeLore left the suites of a renamed package in its new folder
/// under their old names; the next sync names them after it.
#[test]
fn a_suite_an_older_sync_left_with_the_old_package_name_is_named_anew() {
    let dir = linked_big_suite();
    let root = dir.path();
    let vault = root.join("obsidian");
    rename_engine_to_matcher(root);
    run(root);
    let mut meta = VaultMeta::load(&vault).unwrap();
    for entry in meta.notes.values_mut() {
        let old = read(&vault, &entry.path).replace("Tests of matcher", "Tests of engine");
        if entry.path.contains("Tests of matcher") {
            fs::remove_file(vault.join(&entry.path)).unwrap();
            entry.path = entry.path.replace("Tests of matcher", "Tests of engine");
        }
        write(&vault, &entry.path, &old);
        entry.body_hash = cl_vault::body_hash(&old);
        entry.input_hash = "rendered by an older sync".into();
    }
    meta.save(&vault).unwrap();

    let report = run(root);
    assert_suites_named_after_matcher(root, &report);
}

/// The new name of a suite may be another note's: the suite then keeps its
/// own, which is unique, and the other note is left as it is.
#[test]
fn a_suite_keeps_its_name_when_the_new_one_is_taken() {
    let dir = tested_fixture();
    let root = dir.path();
    run(root);
    let vault = root.join("obsidian");
    let own = "# Tests of matcher\n\nMy notes on matching.\n";
    write(&vault, "06-Notes/Tests of matcher.md", own);
    run(root);
    rename_engine_to_matcher(root);
    let report = run(root);
    assert!(
        vault.join("01-Core/matcher/Tests of engine.md").exists(),
        "{report:?}"
    );
    assert!(vault.join(MATCHER_BIG).exists(), "{report:?}");
    assert_eq!(read(&vault, "06-Notes/Tests of matcher.md"), own);
    assert_eq!(report.link_rate, 1.0, "{report:?}");
}

/// The suite of a folder may pass from one package to another while both
/// exist. Neither was renamed, so its note keeps its name, as every note
/// does whose planned title changes.
#[test]
fn a_suite_keeps_its_name_while_the_package_in_it_exists() {
    let test = |package: &str| {
        format!(
            "import {{ {package} }} from \"../{package}/src/index\";\n\nit(\"works\", () => {{\n  {package}();\n}});\n"
        )
    };
    let source = |name: &str| format!("export function {name}() {{\n  return 1;\n}}\n");
    let (_dir, root) = named_repo(
        "shared",
        &[
            ("alpha/package.json", "{ \"name\": \"alpha\" }\n"),
            ("alpha/src/index.ts", &source("alpha")),
            ("beta/package.json", "{ \"name\": \"beta\" }\n"),
            ("beta/src/index.ts", &source("beta")),
            ("tests/a.test.ts", &test("alpha")),
        ],
    );
    run(&root);
    let before = entry_by_id(&root, "suite:dir:tests").path;
    assert_eq!(before, "01-Core/alpha/Tests of alpha.md");
    for name in ["b", "c"] {
        write(&root, &format!("tests/{name}.test.ts"), &test("beta"));
    }
    let report = run(&root);
    assert_eq!(
        entry_by_id(&root, "suite:dir:tests").path,
        before,
        "{report:?}"
    );
    assert!(report.moved.is_empty(), "{report:?}");
}
