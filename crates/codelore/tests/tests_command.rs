//! `codelore tests` and `codelore impacted-tests`: the suite note of a test file.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// The folders the programs of a test keep their data in, in place of the
/// machine's: a program renames CodeWiki's folders when it starts.
const ROOTS: &str = concat!(
    env!("CARGO_TARGET_TMPDIR"),
    "/roots/",
    env!("CARGO_CRATE_NAME")
);

/// Run the binary on the repository `repo` against its own data folder `data`.
fn codelore(repo: &Path, data: &Path, args: &[&str]) -> Output {
    // None of the machine's variables of CodeLore's, under either name.
    cl_core::env::remove_own_in(
        &mut Command::new(env!("CARGO_BIN_EXE_codelore")),
        Path::new(ROOTS),
    )
    .current_dir(repo)
    .args(args)
    .env("CODELORE_DATA_DIR", data)
    .output()
    .expect("the codelore binary runs")
}

fn stdout(output: &Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn repository() -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    let r = repo.path();
    write(
        r,
        "Cargo.toml",
        "[package]\nname = \"demo\"\ndescription = \"Demo crate\"\n",
    );
    write(r, "src/lib.rs", "//! Demo crate.\npub mod math;\n");
    write(
        r,
        "src/math.rs",
        "//! Arithmetic helpers.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
    );
    write(
        r,
        "tests/math.rs",
        "use demo::math::double;\n\n#[test]\nfn doubles() {\n    assert_eq!(double(2), 4);\n}\n",
    );
    repo
}

const NOTE: &str = "01-Core/demo/Tests of demo.md";

#[test]
fn tests_and_impacted_tests_carry_the_suite_note() {
    let repo = repository();
    let data = tempfile::tempdir().unwrap();
    let (r, d) = (repo.path(), data.path());
    stdout(&codelore(r, d, &["update"]));

    let text = stdout(&codelore(r, d, &["tests"]));
    assert!(text.contains("1 tests in 1 files"), "{text}");
    assert!(
        text.lines()
            .any(|line| line == format!("suite  tests/math.rs  {NOTE}")),
        "{text}"
    );
    let json: serde_json::Value =
        serde_json::from_str(&stdout(&codelore(r, d, &["--json", "tests"]))).unwrap();
    assert_eq!(json["test_files"][0]["note"], NOTE);

    let text = stdout(&codelore(r, d, &["impacted-tests", "src/math.rs"]));
    assert!(
        text.lines()
            .any(|line| line == format!("  1 hops  tests/math.rs (1 tests)  {NOTE}")),
        "{text}"
    );
    let json: serde_json::Value = serde_json::from_str(&stdout(&codelore(
        r,
        d,
        &["--json", "impacted-tests", "src/math.rs"],
    )))
    .unwrap();
    assert_eq!(json["test_files"][0]["note"], NOTE);
}

#[test]
fn without_a_vault_the_text_and_the_json_carry_no_note() {
    let repo = repository();
    let data = tempfile::tempdir().unwrap();
    let (r, d) = (repo.path(), data.path());

    let text = stdout(&codelore(r, d, &["tests"]));
    assert!(!text.contains("suite"), "{text}");
    let json: serde_json::Value =
        serde_json::from_str(&stdout(&codelore(r, d, &["--json", "tests"]))).unwrap();
    assert!(json["test_files"][0].get("note").is_none(), "{json}");
    let text = stdout(&codelore(r, d, &["impacted-tests", "src/math.rs"]));
    assert!(
        text.contains("  1 hops  tests/math.rs (1 tests)\n"),
        "{text}"
    );
}
