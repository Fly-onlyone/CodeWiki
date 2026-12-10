//! `proposals`, `approve` and `reject`.

use std::path::Path;

use cw_core::Result;
use cw_vault::proposal;
use cw_wiki::explanations;

pub(super) fn proposals(vault: &Path) -> Result<()> {
    for p in proposal::list(vault)? {
        println!("{} [{:?}] {} — {}", p.id, p.status, p.note_path, p.reason);
    }
    Ok(())
}

pub(super) fn approve(root: &Path, id: String, keep: Vec<String>) -> Result<()> {
    // Retire proposals and an agent's text go through the same
    // steps as in the backend.
    let p = explanations::approve_keeping(root, &id, &keep)?;
    println!("applied {} to {}", p.id, p.note_path);
    Ok(())
}

pub(super) fn reject(root: &Path, id: String) -> Result<()> {
    let p = explanations::reject(root, &id)?;
    println!("rejected {}", p.id);
    Ok(())
}
