//! `tests`, `impacted-tests` and `coverage`.

use std::path::{Path, PathBuf};

use cw_core::Result;
use cw_vault::VaultMeta;
use cw_wiki::service;

use super::print_json;

pub(super) fn tests(root: &Path, vault: &Path, json: bool) -> Result<()> {
    let index = service::open_index(root)?;
    let mut map = cw_wiki::testmap::test_map(root, &index)?;
    if let Ok(meta) = VaultMeta::load(vault) {
        cw_wiki::suites::name_notes(&meta, &mut map.test_files, &mut []);
    }
    if json {
        return print_json(serde_json::to_string_pretty(&map));
    }
    println!(
        "{} tests in {} files",
        map.tests_total,
        map.test_files.len()
    );
    for file in &map.files {
        let reached = file.direct.len() + file.indirect.len();
        if file.unit_tests + reached > 0 {
            println!(
                "{:>3} unit  {:>3} direct  {:>3} indirect  {}",
                file.unit_tests,
                file.direct.len(),
                file.indirect.len(),
                file.path
            );
        }
    }
    for path in &map.untested {
        println!("untested  {path}");
    }
    // The test files that a suite note covers.
    for file in &map.test_files {
        if let Some(note) = &file.note {
            println!("suite  {}  {note}", file.path);
        }
    }
    Ok(())
}

pub(super) fn impacted_tests(
    root: &Path,
    vault: &Path,
    json: bool,
    files: Vec<String>,
) -> Result<()> {
    let index = service::open_index(root)?;
    let changed = if files.is_empty() {
        cw_wiki::gitintel::working_tree_changes(root)
    } else {
        files
    };
    let mut impact = cw_wiki::testmap::impacted_tests(root, &index, &changed)?;
    if let Ok(meta) = VaultMeta::load(vault) {
        cw_wiki::suites::name_notes(&meta, &mut [], &mut impact.test_files);
    }
    if json {
        return print_json(serde_json::to_string_pretty(&impact));
    }
    println!(
        "{} changed files reach {} tests in {} files",
        impact.changed.len(),
        impact.tests_total,
        impact.test_files.len()
    );
    for file in &impact.test_files {
        let note = file
            .note
            .as_ref()
            .map(|note| format!("  {note}"))
            .unwrap_or_default();
        println!(
            "  {} hops  {} ({} tests){note}",
            file.distance,
            file.path,
            file.tests.len()
        );
    }
    for path in &impact.untested_changes {
        println!("  no test reaches {path}");
    }
    for command in &impact.commands {
        println!("{command}");
    }
    Ok(())
}

pub(super) fn coverage(
    root: &Path,
    json: bool,
    report: Option<PathBuf>,
    limit: usize,
) -> Result<()> {
    let index = service::open_index(root)?;
    let fresh = match &report {
        Some(path) => {
            // A path is relative to where the command runs, not to `--repo`.
            let path = std::path::absolute(path).unwrap_or_else(|_| path.clone());
            Some(cw_wiki::coverage::import(root, &index, Some(&path))?)
        }
        None => match cw_wiki::coverage::import(root, &index, None) {
            Ok(data) => Some(data),
            Err(cw_core::Error::NotFound(_)) => None,
            Err(e) => return Err(e),
        },
    };
    let data = match fresh {
        Some(data) => {
            cw_wiki::coverage::save(&index, &data)?;
            data
        }
        None => cw_wiki::coverage::load(&index)?.ok_or_else(|| {
            cw_core::Error::not_found(
                "no coverage report; pass --report <lcov.info or cobertura.xml>",
            )
        })?,
    };
    let summary = cw_wiki::coverage::report(&index, &data, limit)?;
    if json {
        return print_json(serde_json::to_string_pretty(&summary));
    }
    println!(
        "coverage: {:.1}% ({} of {} lines in {} files, from {})",
        summary.percent,
        summary.lines_hit,
        summary.lines_found,
        summary.files.len(),
        summary.source
    );
    for gap in &summary.least_covered {
        println!(
            "{:>5.1}  {:>5.1}% covered  {:>5} lines uncovered  {}",
            gap.score, gap.percent, gap.uncovered_lines, gap.path
        );
    }
    for path in &summary.not_in_report {
        println!("not in report  {path}");
    }
    Ok(())
}
