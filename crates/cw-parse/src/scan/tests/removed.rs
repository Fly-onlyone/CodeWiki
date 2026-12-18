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

/// A folder took the name of a listed file after the listing was made.
/// Windows answers the read of a folder with "access is denied", not with
/// "not found".
#[test]
fn a_file_replaced_by_a_folder_during_the_scan_is_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "src/kept.ts", "export function kept() {}\n");
    write(r, "crates/kept/Cargo.toml", "[package]\nname = \"kept\"\n");
    write(r, ".github/workflows/ci.yml", "name: CI\non: push\n");
    // Each of these was a file when the listing was made.
    for folder in [
        "src/replaced.ts",
        "crates/replaced/Cargo.toml",
        ".github/workflows/replaced.yml",
    ] {
        fs::create_dir_all(r.join(folder)).unwrap();
    }
    let paths = listing(&[
        ".github/workflows/ci.yml",
        ".github/workflows/replaced.yml",
        "crates/kept/Cargo.toml",
        "crates/replaced/Cargo.toml",
        "src/kept.ts",
        "src/replaced.ts",
    ]);

    let facts = scan_listed(r, &paths).unwrap();

    let files: Vec<&str> = facts.files.iter().map(|f| f.path.as_str()).collect();
    assert!(files.contains(&"src/kept.ts"));
    let workflows: Vec<&str> = facts.workflows.iter().map(|w| w.path.as_str()).collect();
    assert_eq!(workflows, [".github/workflows/ci.yml"]);
    let crates: Vec<&str> = facts.crates.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(crates, ["kept"]);
    assert!(
        !format!("{facts:?}").contains("replaced"),
        "a record names a file that a folder replaced: {facts:#?}"
    );
}

/// A file that another program holds open for itself alone is there, so the
/// scan must fail and not retire the file's notes. Only Windows refuses the
/// read of such a file.
#[cfg(windows)]
#[test]
fn a_file_that_cannot_be_read_still_fails_the_scan() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "src/kept.ts", "export function kept() {}\n");
    write(r, "src/locked.ts", "export function locked() {}\n");
    let _held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(r.join("src/locked.ts"))
        .unwrap();
    let paths = listing(&["src/kept.ts", "src/locked.ts"]);

    assert!(scan_listed(r, &paths).is_err());
}
