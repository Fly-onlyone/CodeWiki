//! `codelore migrate-vault`.

use std::path::Path;

use cw_core::{Error, Result, VAULT_DIR};
use cw_vault::migrate::{self, Migrated};

/// Rename the meta folder of the vault of the repository at `repo` from
/// `.codewiki` to `.codelore`, and say what was done.
pub(super) fn migrate_vault(repo: &Path) -> Result<()> {
    let root = repo.canonicalize().map_err(|e| Error::io(repo, e))?;
    match migrate::migrate(&root.join(VAULT_DIR))? {
        Migrated::Moved { from, to } => {
            println!("renamed {} to {}", from.display(), to.display());
            println!("commit the rename together with the notes");
        }
        Migrated::AlreadyNew(dir) => {
            println!("the vault already keeps its metadata in {}", dir.display());
        }
        Migrated::NoVault => println!(
            "{} holds no CodeLore or CodeWiki vault; nothing to rename",
            root.display()
        ),
    }
    Ok(())
}
