//! `reindex`, `status`, `search` and `symbol`: the index as it is.

use std::path::Path;

use cw_core::Result;
use cw_vault::{VaultMeta, proposal};
use cw_wiki::service;

pub(super) fn reindex(root: &Path) -> Result<()> {
    let mut index = service::open_index(root)?;
    let facts = service::reindex(root, &mut index)?;
    println!(
        "indexed {} files, {} symbols, {} edges",
        facts.files.len(),
        facts.symbols.len(),
        facts.edges.len()
    );
    if !facts.files_with_errors.is_empty() {
        println!("{} files had syntax errors", facts.files_with_errors.len());
    }
    Ok(())
}

pub(super) fn status(root: &Path, vault: &Path) -> Result<()> {
    let index = service::open_index(root)?;
    let meta = VaultMeta::load(vault)?;
    let pending = proposal::list(vault)?
        .iter()
        .filter(|p| p.status == proposal::ProposalStatus::Pending)
        .count();
    // Canonical Windows paths carry a `\\?\` prefix nobody types.
    let shown = root.display().to_string();
    println!(
        "repository: {}",
        shown.strip_prefix(r"\\?\").unwrap_or(&shown)
    );
    println!("files indexed: {}", index.files()?.len());
    println!("symbols indexed: {}", index.symbols()?.len());
    println!("notes: {}", meta.notes.len());
    println!("pending proposals: {pending}");
    println!(
        "vault commit: {}",
        meta.manifest
            .last_indexed_commit
            .as_deref()
            .unwrap_or("none")
    );
    println!("stale: {}", service::is_stale(root)?);
    Ok(())
}

pub(super) fn search(
    root: &Path,
    json: bool,
    query: String,
    kind: Option<String>,
    limit: usize,
) -> Result<()> {
    let index = service::open_index(root)?;
    // By words alone: the command sends nothing to an embedder.
    let hits = cw_wiki::semantic::search_with(&index, None, &query, kind.as_deref(), limit)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&hits).unwrap_or_default()
        );
    } else {
        for hit in hits {
            println!(
                "[{}] {} — {}",
                hit.kind,
                hit.key,
                hit.snippet.replace('\n', " ")
            );
        }
    }
    Ok(())
}

pub(super) fn symbol(root: &Path, name: String) -> Result<()> {
    let index = service::open_index(root)?;
    for s in index.find_symbols(&name, 20)? {
        println!(
            "{} ({}) {}:{}",
            s.qualified,
            s.kind.as_str(),
            s.file,
            s.start_line
        );
        println!("    {}", s.signature);
    }
    Ok(())
}
