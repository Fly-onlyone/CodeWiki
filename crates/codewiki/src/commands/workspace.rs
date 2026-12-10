//! `contracts` and `workspace`.

use std::path::Path;

use cw_core::Result;
use cw_wiki::service;

use super::print_json;

pub(super) fn all_contracts(json: bool) -> Result<()> {
    let all = cw_server::workspace::workspace_contracts(&cw_core::paths::data_dir())?;
    if json {
        return print_json(serde_json::to_string_pretty(&all));
    }
    for repo in &all.contracts.repos {
        println!(
            "{}: {} provided, {} consumed",
            repo.repo, repo.provided, repo.consumed
        );
    }
    for failed in &all.errors {
        println!("{}: not read: {}", failed.repo, failed.error);
    }
    println!("\nmatched ({})", all.contracts.matched.len());
    for link in &all.contracts.matched {
        let mut servers: Vec<&str> = link.providers.iter().map(|p| p.repo.as_str()).collect();
        servers.dedup();
        println!(
            "  {}  {}:{}:{}  <- {} ({} routes)",
            link.path,
            link.repo,
            link.file,
            link.line,
            servers.join(", "),
            link.providers.len()
        );
    }
    println!(
        "\nconsumed, provided by no repository ({})",
        all.contracts.unprovided.len()
    );
    for call in &all.contracts.unprovided {
        println!("  {}  {}:{}:{}", call.path, call.repo, call.file, call.line);
    }
    println!(
        "\nprovided, consumed by nothing ({})",
        all.contracts.unconsumed.len()
    );
    for route in &all.contracts.unconsumed {
        println!(
            "  {:<7} {}  {}:{}:{}",
            route.method, route.path, route.repo, route.file, route.line
        );
    }
    Ok(())
}

pub(super) fn contracts(root: &Path, json: bool) -> Result<()> {
    let index = service::open_index(root)?;
    let found = cw_wiki::contracts::scan(root, &index)?;
    if json {
        return print_json(serde_json::to_string_pretty(&found));
    }
    println!("provided ({})", found.provided.len());
    for p in &found.provided {
        println!("  {:<7} {}  {}:{}", p.method, p.path, p.file, p.line);
    }
    println!("consumed ({})", found.consumed.len());
    for c in &found.consumed {
        println!("  {}  {}:{}", c.path, c.file, c.line);
    }
    Ok(())
}

pub(super) fn workspace(json: bool) -> Result<()> {
    let view = cw_server::workspace::workspace(&cw_core::paths::data_dir())?;
    if json {
        return print_json(serde_json::to_string_pretty(&view));
    }
    for repo in &view.repos {
        println!("{}  {}", repo.name, repo.path);
        if let Some(error) = &repo.error {
            println!("  error: {error}");
            continue;
        }
        println!(
            "  {} files, {} symbols, {} notes, {} pending proposals{}",
            repo.files,
            repo.symbols,
            repo.notes,
            repo.pending_proposals,
            if repo.stale { ", stale" } else { "" }
        );
        for h in &repo.hotspots {
            println!(
                "  hotspot {:>5.1}  {} ({} commits, {} lines)",
                h.score, h.path, h.commits, h.lines
            );
        }
    }
    if view.repos.is_empty() {
        println!("no repository is registered with the backend");
    }
    if !view.shared_dependencies.is_empty() {
        println!("\nshared dependencies");
    }
    for dep in &view.shared_dependencies {
        println!("  {}  {}", dep.name, dep.repos.join(", "));
    }
    Ok(())
}
