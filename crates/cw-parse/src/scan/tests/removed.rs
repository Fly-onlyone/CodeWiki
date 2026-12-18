//! Scans of a listing that is older than the files it names.

use super::*;

fn listing(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|p| (*p).to_string()).collect()
}

#[test]
fn a_file_removed_during_the_scan_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        "src/app.ts",
        "import { vanished } from \"./vanished\";\nexport function run() {\n  return vanished();\n}\n",
    );
    write(r, "src/kept.ts", "export function kept() {}\n");
    write(r, "crates/kept/Cargo.toml", "[package]\nname = \"kept\"\n");
    write(r, "crates/kept/src/lib.rs", "pub fn kept() {}\n");
    write(r, ".github/workflows/ci.yml", "name: CI\non: push\n");
    // The listing was made before a commit deleted these three.
    let paths = listing(&[
        ".github/workflows/ci.yml",
        ".github/workflows/vanished.yml",
        "crates/kept/Cargo.toml",
        "crates/kept/src/lib.rs",
        "crates/vanished/Cargo.toml",
        "src/app.ts",
        "src/kept.ts",
        "src/vanished.ts",
    ]);

    let facts = scan_listed(r, &paths).unwrap();

    let files: Vec<&str> = facts.files.iter().map(|f| f.path.as_str()).collect();
    assert!(files.contains(&"src/app.ts") && files.contains(&"src/kept.ts"));
    assert!(!files.iter().any(|p| p.contains("vanished")));
    let workflows: Vec<&str> = facts.workflows.iter().map(|w| w.path.as_str()).collect();
    assert_eq!(workflows, [".github/workflows/ci.yml"]);
    let crates: Vec<&str> = facts.crates.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(crates, ["kept"]);
    // No other record names the files that left, such as an edge to the
    // module of the one that `app.ts` imported.
    assert!(
        !format!("{facts:?}").contains("vanished"),
        "a record names a missing file: {facts:#?}"
    );
}

#[test]
fn a_file_that_cannot_be_read_still_fails_the_scan() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "src/kept.ts", "export function kept() {}\n");
    // A folder where a file is expected: it is there, but cannot be read as
    // a file, so the error is not "not found".
    fs::create_dir_all(r.join("src/locked.ts")).unwrap();
    let paths = listing(&["src/kept.ts", "src/locked.ts"]);

    assert!(scan_listed(r, &paths).is_err());
}
