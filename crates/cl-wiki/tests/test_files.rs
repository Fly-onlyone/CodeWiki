//! Unit tests kept in files of their own (`src/proxy/tests.rs`,
//! `src/store/tests/keep.rs`), integration tests in a folder of their own
//! (`tests/cli/`) and a build script, as the test map, dead code and the
//! security scan read them.

mod support;

use std::fs;
use std::path::Path;

use cl_index::Index;
use cl_wiki::health::{self, Certainty};
use cl_wiki::testmap::{self, TestKind};
use cl_wiki::{security, service};

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn fixture() -> (tempfile::TempDir, Index) {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(r, "crates/net/Cargo.toml", "[package]\nname = \"net\"\n");
    write(
        r,
        "crates/net/build.rs",
        "fn main() {\n    println!(\"cargo:rerun-if-changed=build.rs\");\n}\n\nfn spare_step() {}\n",
    );
    write(
        r,
        "crates/net/src/lib.rs",
        "pub mod proxy;\npub mod rebuild;\npub mod store;\n",
    );
    write(
        r,
        "crates/net/src/proxy.rs",
        "pub fn route(x: u8) -> u8 {\n    x + 1\n}\n\n#[cfg(test)]\nmod tests;\n",
    );
    write(
        r,
        "crates/net/src/proxy/tests.rs",
        "use super::*;\n\nfn spare() -> u8 {\n    1\n}\n\n#[test]\nfn routes() {\n    assert_eq!(route(1), 2);\n}\n\n#[test]\nfn routes_zero() {\n    unsafe { std::env::set_var(\"A\", \"b\") };\n    assert_eq!(route(0), 1);\n}\n",
    );
    write(
        r,
        "crates/net/src/rebuild.rs",
        "pub fn again() {}\n\nfn forgotten() {}\n",
    );
    write(
        r,
        "crates/net/src/store/mod.rs",
        "pub fn keep(x: u8) -> u8 {\n    x\n}\n\n#[cfg(test)]\nmod tests;\n",
    );
    write(r, "crates/net/src/store/tests/mod.rs", "mod keep;\n");
    write(
        r,
        "crates/net/src/store/tests/keep.rs",
        "use crate::store::keep;\n\n#[test]\nfn keeps() {\n    assert_eq!(keep(1), 1);\n}\n",
    );
    write(
        r,
        "crates/net/tests/cli/main.rs",
        "mod args;\n\n#[test]\nfn runs() {\n    assert_eq!(net::proxy::route(0), 1);\n}\n",
    );
    write(
        r,
        "crates/net/tests/cli/args.rs",
        "#[test]\nfn parses() {\n    assert_eq!(net::store::keep(2), 2);\n}\n",
    );
    let mut index = Index::open_in_memory().unwrap();
    support::no_model_server();
    service::reindex(r, &mut index).unwrap();
    (dir, index)
}

#[test]
fn unit_tests_apart_credit_their_module_and_run_with_it() {
    let (dir, index) = fixture();
    let map = testmap::test_map(dir.path(), &index).unwrap();

    let found: Vec<(&str, TestKind, &str)> = map
        .test_files
        .iter()
        .map(|t| (t.path.as_str(), t.kind, t.command.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (
                "crates/net/src/proxy/tests.rs",
                TestKind::Unit,
                "cargo test -p net --lib proxy::tests::"
            ),
            (
                "crates/net/src/store/tests/keep.rs",
                TestKind::Unit,
                "cargo test -p net --lib store::tests::keep::"
            ),
            (
                "crates/net/tests/cli/args.rs",
                TestKind::Integration,
                "cargo test -p net --test cli"
            ),
            (
                "crates/net/tests/cli/main.rs",
                TestKind::Integration,
                "cargo test -p net --test cli"
            ),
        ]
    );
    // Test code is no source file of the map; the module it tests holds
    // its tests.
    let unit_tests = |path: &str| {
        map.files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.unit_tests)
    };
    assert_eq!(unit_tests("crates/net/src/proxy/tests.rs"), None);
    assert_eq!(unit_tests("crates/net/src/store/tests/keep.rs"), None);
    assert_eq!(unit_tests("crates/net/src/proxy.rs"), Some(2));
    assert_eq!(unit_tests("crates/net/src/store/mod.rs"), Some(1));

    // Cargo runs a build script; no test does.
    assert!(
        !map.untested.iter().any(|f| f == "crates/net/build.rs"),
        "{:?}",
        map.untested
    );
    assert!(
        map.untested
            .iter()
            .any(|f| f == "crates/net/src/rebuild.rs")
    );

    let near = map.nearest(&["crates/net/src/store/mod.rs".to_string()]);
    // The one test of the module is not in its file, but in one beside it.
    assert_eq!(near.inline_tests, 0);
    assert_eq!(near.unit_files, ["crates/net/src/store/tests/keep.rs"]);
    assert_eq!(near.unit_file_tests, 1);
    assert!(near.reached);
    assert!(
        near.commands
            .contains(&"cargo test -p net --lib store::tests::keep::".to_string()),
        "{:?}",
        near.commands
    );

    let changed = ["crates/net/src/proxy.rs".to_string()];
    let impact = testmap::impacted_tests(dir.path(), &index, &changed).unwrap();
    let apart = impact
        .test_files
        .iter()
        .find(|t| t.path == "crates/net/src/proxy/tests.rs")
        .expect("the unit tests of proxy.rs");
    assert_eq!(apart.distance, 0);
    assert_eq!(apart.because, ["crates/net/src/proxy.rs"]);
    assert!(
        impact
            .commands
            .contains(&"cargo test -p net --lib proxy::tests::".to_string())
    );
    assert!(impact.untested_changes.is_empty());
}

#[test]
fn test_files_and_build_scripts_are_no_dead_or_risky_code() {
    let (dir, index) = fixture();
    let dead = health::dead_code(&index).unwrap();
    for file in ["crates/net/src/proxy/tests.rs", "crates/net/build.rs"] {
        assert!(
            !dead.iter().any(|d| d.file == file),
            "{file} is test or build code: {dead:?}"
        );
    }
    // A module whose name ends in `build` is production code.
    let forgotten = dead
        .iter()
        .find(|d| d.qualified.ends_with("rebuild::forgotten"))
        .expect("an unused function of rebuild.rs");
    assert_eq!(forgotten.certainty, Certainty::Likely);

    let findings = security::scan(dir.path(), &index).unwrap();
    assert!(
        !findings.iter().any(|f| f.file.contains("/tests")),
        "{findings:?}"
    );
}
