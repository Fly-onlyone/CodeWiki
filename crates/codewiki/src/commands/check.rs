//! `codewiki check`: every analysis, for CI.

use std::path::{Path, PathBuf};

use cw_core::Result;
use cw_wiki::service;

pub(super) fn check(
    root: &Path,
    format: String,
    fail_on: String,
    output: Option<PathBuf>,
) -> Result<()> {
    let threshold = match fail_on.as_str() {
        "never" => None,
        other => Some(cw_wiki::ci::Level::parse(other).ok_or_else(|| {
            cw_core::Error::invalid(format!(
                "unknown --fail-on value '{other}'; use note, warning, error or never"
            ))
        })?),
    };
    let index = service::open_index(root)?;
    let findings = cw_wiki::ci::check(root, &index)?;
    let gate = threshold.unwrap_or(cw_wiki::ci::Level::Error);
    let report = match format.as_str() {
        "text" => cw_wiki::ci::to_text(&findings),
        "sarif" => {
            serde_json::to_string_pretty(&cw_wiki::ci::to_sarif(&findings)).unwrap_or_default()
        }
        "junit" => cw_wiki::ci::to_junit(&findings, gate),
        other => {
            return Err(cw_core::Error::invalid(format!(
                "unknown --format value '{other}'; use text, sarif or junit"
            )));
        }
    };
    match output {
        Some(path) => std::fs::write(&path, report).map_err(|e| cw_core::Error::io(&path, e))?,
        None => print!("{report}"),
    }
    if threshold.is_some_and(|level| cw_wiki::ci::fails(&findings, level)) {
        return Err(cw_core::Error::invalid(format!(
            "check failed: findings at or above '{fail_on}'"
        )));
    }
    Ok(())
}
