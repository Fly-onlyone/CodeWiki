//! `codelore migrate-vault`: rename a vault's meta folder from the name it
//! had under CodeWiki ([`LEGACY_MANIFEST_DIR`]) to [`MANIFEST_DIR`].
//!
//! Nothing renames it by itself ([`cl_core::vault_meta`]): the folder is
//! committed with the notes, so its owner chooses when the rename lands.

use std::path::{Path, PathBuf};

use cl_core::vault_meta::LEGACY_MANIFEST_DIR;
use cl_core::{Error, MANIFEST_DIR, Result};

/// What [`migrate`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Migrated {
    /// The legacy folder was renamed.
    Moved { from: PathBuf, to: PathBuf },
    /// The vault already has the new folder alone.
    AlreadyNew(PathBuf),
    /// The vault has no meta folder under either name.
    NoVault,
}

/// Rename the meta folder of `vault` from `.codewiki` to `.codelore`.
/// Refuses when both exist, and when the rename fails.
pub fn migrate(vault: &Path) -> Result<Migrated> {
    migrate_with(vault, |from, to| std::fs::rename(from, to))
}

fn migrate_with(
    vault: &Path,
    rename: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> Result<Migrated> {
    let (new, old) = (vault.join(MANIFEST_DIR), vault.join(LEGACY_MANIFEST_DIR));
    match (new.exists(), old.exists()) {
        (true, true) => Err(Error::invalid(format!(
            "both {} and {} exist; keep the one with the wiki's metadata, remove the other, \
             and run migrate-vault again",
            new.display(),
            old.display()
        ))),
        (true, false) => Ok(Migrated::AlreadyNew(new)),
        (false, false) => Ok(Migrated::NoVault),
        (false, true) => match rename(&old, &new) {
            Ok(()) => Ok(Migrated::Moved { from: old, to: new }),
            Err(error) => Err(Error::invalid(format!(
                "could not rename {} to {}: {error}; stop CodeLore and try again",
                old.display(),
                new.display()
            ))),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VaultMeta;

    fn old_vault() -> tempfile::TempDir {
        let vault = tempfile::tempdir().unwrap();
        let old = vault.path().join(".codewiki");
        std::fs::create_dir_all(old.join("proposals")).unwrap();
        std::fs::write(old.join("manifest.json"), "{}\n").unwrap();
        vault
    }

    #[test]
    fn an_old_vault_is_renamed_and_then_read_from_the_new_folder() {
        let vault = old_vault();
        let done = migrate(vault.path()).unwrap();
        assert_eq!(
            done,
            Migrated::Moved {
                from: vault.path().join(".codewiki"),
                to: vault.path().join(".codelore"),
            }
        );
        assert!(vault.path().join(".codelore/manifest.json").is_file());
        assert!(vault.path().join(".codelore/proposals").is_dir());
        assert!(!vault.path().join(".codewiki").exists());
        assert_eq!(VaultMeta::dir(vault.path()), vault.path().join(".codelore"));
        // Run again, it has nothing left to do.
        assert_eq!(
            migrate(vault.path()).unwrap(),
            Migrated::AlreadyNew(vault.path().join(".codelore"))
        );
    }

    #[test]
    fn both_folders_are_refused_and_left_alone() {
        let vault = old_vault();
        std::fs::create_dir(vault.path().join(".codelore")).unwrap();
        let error = migrate(vault.path()).unwrap_err().to_string();
        assert!(error.contains("both"), "{error}");
        assert!(vault.path().join(".codewiki/manifest.json").is_file());
        assert!(vault.path().join(".codelore").is_dir());
    }

    #[test]
    fn a_failed_rename_says_to_stop_codelore() {
        let vault = old_vault();
        let error = migrate_with(vault.path(), |_, _| {
            Err(std::io::Error::other("the file is open"))
        })
        .unwrap_err()
        .to_string();
        assert!(error.contains("stop CodeLore and try again"), "{error}");
        assert!(vault.path().join(".codewiki/manifest.json").is_file());
    }

    #[test]
    fn a_folder_without_a_vault_has_nothing_to_rename() {
        let vault = tempfile::tempdir().unwrap();
        assert_eq!(migrate(vault.path()).unwrap(), Migrated::NoVault);
    }
}
