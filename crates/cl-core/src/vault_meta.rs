//! Where a vault keeps its machine metadata: [`crate::MANIFEST_DIR`], or the
//! folder a vault made by CodeWiki has, [`LEGACY_MANIFEST_DIR`].
//!
//! A vault is never moved silently: its metadata is committed with the notes,
//! and a rename would show as every file deleted and added again. A vault
//! made before the rename keeps `.codewiki/` until its owner runs
//! `codelore migrate-vault`.

use std::path::{Path, PathBuf};

use crate::MANIFEST_DIR;

/// The meta folder of a vault made when CodeLore was called CodeWiki. Read
/// and written in place; a later release removes it.
pub const LEGACY_MANIFEST_DIR: &str = ".codewiki";

/// The meta folder of `vault`: `.codelore/` when it exists, else `.codewiki/`
/// when that exists, else `.codelore/` for a new vault.
pub fn dir(vault: &Path) -> PathBuf {
    let new = vault.join(MANIFEST_DIR);
    if new.is_dir() {
        return new;
    }
    let legacy = vault.join(LEGACY_MANIFEST_DIR);
    if legacy.is_dir() { legacy } else { new }
}

/// Whether `vault` holds a meta folder under either name.
pub fn exists(vault: &Path) -> bool {
    dir(vault).is_dir()
}

/// The file names a meta folder may have, the current one first.
pub const NAMES: [&str; 2] = [MANIFEST_DIR, LEGACY_MANIFEST_DIR];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_vault_gets_the_new_folder() {
        let vault = tempfile::tempdir().unwrap();
        assert_eq!(dir(vault.path()), vault.path().join(".codelore"));
        assert!(!exists(vault.path()));
    }

    #[test]
    fn an_old_vault_keeps_its_folder() {
        let vault = tempfile::tempdir().unwrap();
        std::fs::create_dir(vault.path().join(".codewiki")).unwrap();
        assert_eq!(dir(vault.path()), vault.path().join(".codewiki"));
        assert!(exists(vault.path()));
    }

    #[test]
    fn with_both_folders_the_new_one_is_used() {
        let vault = tempfile::tempdir().unwrap();
        std::fs::create_dir(vault.path().join(".codewiki")).unwrap();
        std::fs::create_dir(vault.path().join(".codelore")).unwrap();
        assert_eq!(dir(vault.path()), vault.path().join(".codelore"));
    }
}
