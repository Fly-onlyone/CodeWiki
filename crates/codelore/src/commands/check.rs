//! `codelore check`: every analysis, for CI.

use std::path::{Path, PathBuf};

use cl_core::Result;
use cl_wiki::service;

pub(super) fn check(
    root: &Path,
    format: String,
    fail_on: String,
    output: Option<PathBuf>,
) -> Result<()> {
    let threshold = match fail_on.as_str() {
        "never" => None,
        other => Some(cl_wiki::ci::Level::parse(other).ok_or_else(|| {
            cl_core::Error::invalid(format!(
                "unknown --fail-on value '{other}'; use note, warning, error or never"
            ))
        })?),
    };
    let index = service::open_index(root)?;
    let findings = cl_wiki::ci::check(root, &index)?;
    let gate = threshold.unwrap_or(cl_wiki::ci::Level::Error);
    let report = match format.as_str() {
        "text" => cl_wiki::ci::to_text(&findings),
        "sarif" => {
            serde_json::to_string_pretty(&cl_wiki::ci::to_sarif(&findings)).unwrap_or_default()
        }
        "junit" => cl_wiki::ci::to_junit(&findings, gate),
        other => {
            return Err(cl_core::Error::invalid(format!(
                "unknown --format value '{other}'; use text, sarif or junit"
            )));
        }
    };
    match output {
        Some(path) => std::fs::write(&path, report).map_err(|e| cl_core::Error::io(&path, e))?,
        None => print!("{report}"),
    }
    if threshold.is_some_and(|level| cl_wiki::ci::fails(&findings, level)) {
        return Err(cl_core::Error::invalid(format!(
            "check failed: findings at or above '{fail_on}'"
        )));
    }
    Ok(())
}
