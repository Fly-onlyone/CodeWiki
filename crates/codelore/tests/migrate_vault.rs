//! `codelore migrate-vault`: the meta folder of a vault made by CodeWiki is
//! renamed to `.codelore`, and nothing is renamed when both exist.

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

/// Run the binary in `cwd` with its own data folder `data`.
fn codelore(cwd: &Path, data: &Path, args: &[&str]) -> Output {
    // None of the machine's variables of CodeLore's, under either name.
    cl_core::env::remove_own_in(
        &mut Command::new(env!("CARGO_BIN_EXE_codelore")),
        Path::new(ROOTS),
    )
    .current_dir(cwd)
    .args(args)
    .env("CODELORE_DATA_DIR", data)
    .output()
    .expect("the codelore binary runs")
}

fn old_vault(repo: &Path) {
    let old = repo.join("obsidian/.codewiki");
    fs::create_dir_all(&old).unwrap();
    fs::write(old.join("manifest.json"), "{}\n").unwrap();
}

#[test]
fn the_old_meta_folder_is_renamed_in_the_named_repository() {
    let (repo, data, elsewhere) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    old_vault(repo.path());
    let named = repo.path().to_str().unwrap();
    let output = codelore(elsewhere.path(), data.path(), &["migrate-vault", named]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(text.contains("renamed"), "{text}");
    assert!(
        repo.path()
            .join("obsidian/.codelore/manifest.json")
            .is_file()
    );
    assert!(!repo.path().join("obsidian/.codewiki").exists());

    // The current folder is the repository when none is named.
    let again = codelore(repo.path(), data.path(), &["migrate-vault"]);
    assert_eq!(again.status.code(), Some(0));
    let text = String::from_utf8_lossy(&again.stdout);
    assert!(text.contains("already"), "{text}");
}

#[test]
fn both_meta_folders_are_refused() {
    let (repo, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    old_vault(repo.path());
    fs::create_dir_all(repo.path().join("obsidian/.codelore")).unwrap();
    let output = codelore(repo.path(), data.path(), &["migrate-vault"]);
    assert_ne!(output.status.code(), Some(0));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("both"), "{error}");
    assert!(
        repo.path()
            .join("obsidian/.codewiki/manifest.json")
            .is_file()
    );
}
