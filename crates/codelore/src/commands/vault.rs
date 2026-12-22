//! `codelore migrate-vault`.

use std::path::Path;

use cl_core::paths::strip_verbatim;
use cl_core::{Error, Result, VAULT_DIR};
use cl_vault::migrate::{self, Migrated};

/// Rename the meta folder of the vault of the repository at `repo` from
/// `.codewiki` to `.codelore`, and say what was done.
pub(super) fn migrate_vault(repo: &Path) -> Result<()> {
    let root = repo.canonicalize().map_err(|e| Error::io(repo, e))?;
    // Canonical Windows paths carry a `\\?\` prefix nobody types.
    let shown = |path: &Path| strip_verbatim(path).display().to_string();
    match migrate::migrate(&root.join(VAULT_DIR))? {
        Migrated::Moved { from, to } => {
            println!("renamed {} to {}", shown(&from), shown(&to));
            println!("commit the rename together with the notes");
        }
        Migrated::AlreadyNew(dir) => {
            println!("the vault already keeps its metadata in {}", shown(&dir));
        }
        Migrated::NoVault => println!(
            "{} holds no CodeLore or CodeWiki vault; nothing to rename",
            shown(&root)
        ),
    }
    Ok(())
}
