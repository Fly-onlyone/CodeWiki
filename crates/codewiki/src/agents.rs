//! `codewiki agents`: the folders kept from coding agents.

use std::path::PathBuf;
use std::process::ExitCode;

use crate::AgentsAction;

/// Run `codewiki agents`. A list that cannot be read is reported, never
/// overwritten, and every action then fails.
pub(crate) fn run(action: AgentsAction, json: bool) -> ExitCode {
    use cw_core::agents_off::{self, Added, Block, Removed};
    let data = cw_core::paths::data_dir();
    let broken = |_: cw_core::Error| {
        eprintln!("{}", agents_off::unreadable(&agents_off::file(&data)));
        ExitCode::FAILURE
    };
    // The list was read; writing it failed.
    let unwritten = |e: cw_core::Error| {
        eprintln!("could not change the list of folders kept from coding agents: {e}");
        ExitCode::FAILURE
    };
    let here = || std::env::current_dir().unwrap_or_default();
    let target = |folder: Option<PathBuf>| match folder {
        Some(folder) => agents_off::normalize(&folder, &here()),
        None => agents_off::normalize(&here(), &here()),
    };
    // A change reads the list first, so that only a list that cannot be read
    // is reported as one.
    if matches!(action, AgentsAction::Off { .. } | AgentsAction::On { .. })
        && let Err(e) = agents_off::load(&data)
    {
        return broken(e);
    }
    match action {
        AgentsAction::Off { folder } => match agents_off::add(&data, &target(folder)) {
            Ok(Added::Added(folder)) => {
                println!("kept from coding agents: {}", folder.display());
                ExitCode::SUCCESS
            }
            Ok(Added::CoveredBy(entry)) => {
                println!("already kept from coding agents by {}", entry.display());
                ExitCode::SUCCESS
            }
            Err(e) => unwritten(e),
        },
        AgentsAction::On { folder } => match agents_off::remove(&data, &target(folder.clone())) {
            Ok(Removed::Removed(entry)) => {
                // A parent entry may cover the folder too.
                let rest = agents_off::load(&data).unwrap_or_default();
                if let Some(parent) = agents_off::covering(&rest, &target(folder)) {
                    println!("still kept from coding agents by {}", parent.display());
                    return ExitCode::FAILURE;
                }
                println!("coding agents allowed again: {}", entry.display());
                ExitCode::SUCCESS
            }
            Ok(Removed::NotListed) => {
                println!("not listed: {}", target(folder).display());
                ExitCode::SUCCESS
            }
            Ok(Removed::CoveredBy(entry)) => {
                println!(
                    "kept from coding agents by {}; remove that entry to let agents in",
                    entry.display()
                );
                ExitCode::FAILURE
            }
            Err(e) => unwritten(e),
        },
        AgentsAction::List => match agents_off::load(&data) {
            Ok(entries) => {
                if json {
                    println!("{}", serde_json::json!({ "folders": entries }));
                } else if entries.is_empty() {
                    println!("no folder is kept from coding agents");
                } else {
                    for entry in entries {
                        println!("{}", entry.display());
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => broken(e),
        },
        AgentsAction::Status { folder } => match agents_off::load(&data) {
            Ok(entries) => {
                let block = agents_off::blocking(&entries, &target(folder));
                if json {
                    let (covered_by, contains) = match &block {
                        Some(Block::Covered(entry)) => (Some(entry), None),
                        Some(Block::Contains(entry)) => (None, Some(entry)),
                        None => (None, None),
                    };
                    println!(
                        "{}",
                        serde_json::json!({ "covered_by": covered_by, "contains": contains })
                    );
                } else {
                    match &block {
                        Some(Block::Covered(entry)) => {
                            println!("kept from coding agents by {}", entry.display());
                        }
                        Some(Block::Contains(entry)) => {
                            println!("kept from coding agents: contains {}", entry.display());
                        }
                        None => println!("open to coding agents"),
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => broken(e),
        },
    }
}
