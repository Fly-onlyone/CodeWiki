//! `decisions`, `why` and `agent-docs`.

use std::path::Path;

use cw_core::{Result, VAULT_DIR};
use cw_wiki::service;

pub(super) fn decisions(root: &Path, new: Option<String>) -> Result<()> {
    if let Some(title) = new {
        let path = cw_wiki::decisions::create(root, &title)?;
        println!("created {VAULT_DIR}/{path}");
        return Ok(());
    }
    let index = service::open_index(root)?;
    for d in cw_wiki::decisions::list(root, &index)? {
        let flag = if d.stale { "  STALE" } else { "" };
        println!("[{}]{flag}  {} — {}", d.status, d.path, d.title);
        for reason in &d.stale_reasons {
            println!("      {reason}");
        }
    }
    Ok(())
}

pub(super) fn why(root: &Path, target: String) -> Result<()> {
    let index = service::open_index(root)?;
    let why = cw_wiki::decisions::why(root, &index, &target)?;
    println!("{}", why.file);
    for d in &why.decisions {
        println!("  decision [{}] {} — {}", d.status, d.path, d.title);
    }
    for r in &why.rationale {
        println!("  {} ({}):", r.section, r.note);
        for line in r.text.lines() {
            println!("    {line}");
        }
    }
    for c in &why.commits {
        println!("  {} {} {} — {}", c.hash, c.date, c.author, c.subject);
    }
    Ok(())
}

pub(super) fn agent_docs(root: &Path) -> Result<()> {
    let index = service::open_index(root)?;
    let changed = cw_wiki::agentdocs::apply(root, &index)?;
    if changed.is_empty() {
        println!("briefing already up to date");
    }
    for file in changed {
        println!("updated {file}");
    }
    Ok(())
}
