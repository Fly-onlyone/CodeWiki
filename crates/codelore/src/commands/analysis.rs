//! The analyses that print findings: dead code, documentation drift, health, hotspots, risk, security and refactoring.

use std::path::Path;

use cw_core::Result;
use cw_wiki::service;

use super::print_json;

pub(super) fn dead_code(root: &Path) -> Result<()> {
    let index = service::open_index(root)?;
    for d in cw_wiki::health::dead_code(&index)? {
        println!(
            "{:?}  {}:{}  {} ({}, {} lines) — {}",
            d.certainty, d.file, d.line, d.qualified, d.kind, d.lines, d.reason
        );
    }
    Ok(())
}

pub(super) fn doc_drift(root: &Path) -> Result<()> {
    let index = service::open_index(root)?;
    let report = cw_wiki::health::doc_drift(root, &index)?;
    println!(
        "coverage: {:.1}% ({} of {} source files cited by a note)",
        report.coverage * 100.0,
        report.documented_files,
        report.source_files
    );
    for d in &report.drift {
        println!("{:?}  {} — {}", d.kind, d.note, d.detail);
    }
    for path in &report.undocumented {
        println!("undocumented  {path}");
    }
    Ok(())
}

pub(super) fn health(root: &Path) -> Result<()> {
    let index = service::open_index(root)?;
    for h in cw_wiki::health::file_health(&index)? {
        if h.findings.is_empty() {
            continue;
        }
        println!("{:>2}/10  {}", h.score, h.path);
        for f in &h.findings {
            println!("        [{}] {}", f.detector, f.message);
        }
    }
    Ok(())
}

pub(super) fn hotspots(root: &Path) -> Result<()> {
    let index = service::open_index(root)?;
    let intel = cw_wiki::gitintel::load(&index)?;
    for h in cw_wiki::gitintel::hotspots(&index, &intel, 25)? {
        println!(
            "{:>5.1}  {:>4} commits  {:>5} lines  bus {}  {}",
            h.score, h.commits, h.lines, h.bus_factor, h.path
        );
    }
    Ok(())
}

pub(super) fn risk(root: &Path, file: Option<String>) -> Result<()> {
    let index = service::open_index(root)?;
    let intel = cw_wiki::gitintel::load(&index)?;
    match file {
        Some(file) => {
            let risk = cw_wiki::gitintel::file_risk(&index, &intel, &file.replace('\\', "/"))?;
            println!("{} — {:?} ({}/100)", risk.path, risk.level, risk.score);
            for reason in &risk.reasons {
                println!("  - {reason}");
            }
        }
        None => {
            let changed = cw_wiki::gitintel::working_tree_changes(root);
            let risk = cw_wiki::gitintel::change_risk(&index, &intel, &changed)?;
            println!(
                "{} changed files — {:?} ({}/100)",
                changed.len(),
                risk.level,
                risk.score
            );
            for partner in &risk.missing_partners {
                println!(
                    "  usually changed together, not in this change: {} ({} times)",
                    partner.path, partner.together
                );
            }
            println!(
                "  {} files outside the change depend on it",
                risk.affected.len()
            );
        }
    }
    Ok(())
}

pub(super) fn security(root: &Path, json: bool, level: String) -> Result<()> {
    let floor = cw_wiki::ci::Level::parse(&level).ok_or_else(|| {
        cw_core::Error::invalid(format!(
            "unknown --level value '{level}'; use note, warning or error"
        ))
    })?;
    let index = service::open_index(root)?;
    let mut findings = cw_wiki::security::scan(root, &index)?;
    findings.retain(|f| f.level >= floor);
    if json {
        return print_json(serde_json::to_string_pretty(&findings));
    }
    for f in &findings {
        println!(
            "{}: {}:{}: [{}] {}",
            f.level.as_str(),
            f.file,
            f.line,
            f.rule,
            f.message
        );
    }
    println!("{} findings", findings.len());
    Ok(())
}

pub(super) fn refactor(root: &Path, json: bool, limit: usize) -> Result<()> {
    let index = service::open_index(root)?;
    let mut plan = cw_wiki::refactor::plan(&index)?;
    plan.truncate(limit);
    if json {
        return print_json(serde_json::to_string_pretty(&plan));
    }
    for (number, s) in plan.iter().enumerate() {
        println!("{}. {} (priority {})", number + 1, s.title, s.priority);
        for line in &s.evidence {
            println!("     - {line}");
        }
        for (step, line) in s.steps.iter().enumerate() {
            println!("     {}. {line}", step + 1);
        }
    }
    if plan.is_empty() {
        println!("nothing to suggest");
    }
    Ok(())
}
