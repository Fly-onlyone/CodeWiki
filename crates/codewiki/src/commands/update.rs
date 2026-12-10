//! `codewiki init` and `codewiki update`: bring the wiki up to date and report what changed.

#[cfg(test)]
mod tests;

use std::path::Path;

use cw_core::Result;
use cw_core::proposal_review::{self, Mode};
use cw_wiki::{explanations, service};

pub(super) fn run(root: &Path, json: bool) -> Result<()> {
    let mut report = service::update(root)?;
    // Only after an update that succeeded, as in the backend. The
    // mode the app set: with approve everything on, a proposal the
    // update made does not wait here either, and the report does not
    // count it as waiting.
    if proposal_review::load() == Mode::ApproveAll {
        let approved = approve_everything(root);
        report.mark_approved(approved.into_iter().filter_map(|done| done.note_path));
    }
    print_report(&report, json)?;
    if !report.approved.is_empty() && !json {
        println!(
            "Approved {} proposals (approve everything is on).",
            report.approved.len()
        );
    }
    Ok(())
}

/// The lines `codewiki update` prints for a run.
fn report_text(report: &cw_wiki::Report) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let _ = writeln!(out, "notes: {} total", report.notes_total);
    let _ = writeln!(out, "written: {}", report.written.len());
    let _ = writeln!(out, "kept: {}", report.kept);
    let _ = writeln!(out, "proposed: {}", report.proposed.len());
    let _ = writeln!(out, "removed: {}", report.removed.len());
    let _ = writeln!(out, "adopted: {}", report.adopted.len());
    let _ = writeln!(out, "lint warnings: {}", report.lint_warnings);
    for rule in &report.lint_rules {
        let mut notes = rule.notes.join(", ");
        if rule.more > 0 {
            notes.push_str(&format!(" and {} more", rule.more));
        }
        let _ = writeln!(out, "  {}: {} ({notes})", rule.rule, rule.count);
    }
    let _ = writeln!(out, "links resolved: {:.1}%", report.link_rate * 100.0);
    // CodeWiki writes a note's facts; a coding agent explains it.
    let _ = writeln!(
        out,
        "facts refreshed, explanation kept: {}",
        report.merged.len()
    );
    let _ = writeln!(out, "explanation may be behind: {}", report.behind.len());
    let _ = writeln!(out, "not explained yet: {}", report.unexplained);
    if report.incomplete > 0 {
        let _ = writeln!(
            out,
            "without the section about their tests: {}",
            report.incomplete
        );
    }
    for path in &report.proposed {
        let _ = writeln!(out, "  proposal queued for {path}");
    }
    for path in &report.behind {
        let _ = writeln!(out, "  explanation may be behind in {path}");
    }
    // Not in the agents' queue: what an agent wrote would be a proposal.
    for path in &report.behind_edited {
        let _ = writeln!(
            out,
            "  explanation may be behind in {path}, a note edited by hand: yours to update"
        );
    }
    // What became of notes whose subject is gone or moved.
    for line in &report.summary {
        let _ = writeln!(out, "{line}");
    }
    if !report.behind.is_empty() || report.unexplained > 0 || report.incomplete > 0 {
        let _ = writeln!(
            out,
            "A coding agent writes the explanations: in Claude Code with the CodeWiki plugin, run /codewiki:write-notes."
        );
    }
    out
}

fn print_report(report: &cw_wiki::Report, json: bool) -> Result<()> {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(report).unwrap_or_default()
        );
        return Ok(());
    }
    print!("{}", report_text(report));
    Ok(())
}

/// Approve every proposal of the repository at `root` that waits, for the
/// mode "approve everything", and index the notes they wrote. A proposal that
/// cannot be approved stays for a person and is named on stderr. Returns the
/// proposals it approved.
fn approve_everything(root: &std::path::Path) -> Vec<explanations::Decided> {
    let results = explanations::approve_waiting(root, proposal_review::APPROVE_ALL_BY);
    for failed in results.iter().filter(|r| !r.ok) {
        eprintln!(
            "warning: proposal {} was left for a person: {}",
            failed.id,
            failed.error.as_deref().unwrap_or("it failed")
        );
    }
    let approved: Vec<explanations::Decided> = results.into_iter().filter(|r| r.ok).collect();
    if !approved.is_empty() {
        let indexed =
            service::open_index(root).and_then(|mut index| service::index_notes(root, &mut index));
        if let Err(e) = indexed {
            eprintln!("warning: could not index the approved notes: {e}");
        }
    }
    approved
}
