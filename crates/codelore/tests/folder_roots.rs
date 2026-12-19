//! A program a test starts moves the CodeWiki folders of the roots it was
//! given and no others: `cw_core::env::remove_own_in` is what keeps a test run
//! from renaming the folders of the machine it runs on.

#![cfg(windows)]

use std::path::Path;
use std::process::Command;

use cw_core::paths::{APP_FOLDER, LEGACY_APP_FOLDER};

/// An old data folder under `root` (`roaming` or `local`) holding a file.
fn seed(root: &Path, kind: &str) {
    let old = root.join(kind).join(LEGACY_APP_FOLDER);
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("marker.txt"), kind).unwrap();
}

#[test]
fn a_started_program_moves_only_the_folders_of_its_own_roots() {
    let temp = tempfile::tempdir().unwrap();
    let (roots, other) = (temp.path().join("roots"), temp.path().join("other"));
    for kind in ["roaming", "local"] {
        seed(&roots, kind);
        seed(&other, kind);
    }
    let work = tempfile::tempdir().unwrap();

    let mut command = Command::new(env!("CARGO_BIN_EXE_codelore"));
    let output = cw_core::env::remove_own_in(&mut command, &roots)
        .current_dir(work.path())
        .args(["agents", "list"])
        .output()
        .expect("the codelore binary runs");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    for kind in ["roaming", "local"] {
        // The folder under the given roots was moved, with what it held.
        assert!(!roots.join(kind).join(LEGACY_APP_FOLDER).exists(), "{kind}");
        assert_eq!(
            std::fs::read_to_string(roots.join(kind).join(APP_FOLDER).join("marker.txt")).unwrap(),
            kind
        );
        // The one outside them was not touched.
        assert_eq!(
            std::fs::read_to_string(other.join(kind).join(LEGACY_APP_FOLDER).join("marker.txt"))
                .unwrap(),
            kind
        );
        assert!(!other.join(kind).join(APP_FOLDER).exists(), "{kind}");
    }
}
