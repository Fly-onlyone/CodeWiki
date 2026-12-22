//! CodeLore command line.

mod agents;
mod commands;
mod hook;
mod serve;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use hook::HookEvent;

#[derive(Parser)]
#[command(
    name = "codelore",
    version,
    about = "Generate and maintain a codebase wiki"
)]
struct Cli {
    /// Repository root. Defaults to the current directory.
    #[arg(long, global = true, default_value = ".")]
    repo: PathBuf,
    /// Print machine-readable JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Index the repository and generate the vault for the first time.
    Init,
    /// Re-index and regenerate notes affected by source changes.
    Update,
    /// Rebuild the index without touching notes.
    Reindex,
    /// Show index and vault state.
    Status,
    /// Full-text search across notes, symbols and files.
    Search {
        query: String,
        /// Restrict to `note`, `symbol` or `file`.
        #[arg(long)]
        kind: Option<String>,
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// Look up symbols by name.
    Symbol { name: String },
    /// List decision records, or create one with `--new <title>`.
    Decisions {
        /// Create a decision note from the template with this title.
        #[arg(long)]
        new: Option<String>,
    },
    /// Why a file or symbol is the way it is: decisions, recorded rationale, recent commits.
    Why { target: String },
    /// Write a short project briefing into CLAUDE.md and AGENTS.md, between
    /// marker comments. Text outside the markers is never changed.
    AgentDocs,
    /// Run every analysis and report findings for CI. Exits with status 1
    /// when a finding is at or above `--fail-on`.
    Check {
        /// Output format: `text`, `sarif` or `junit`.
        #[arg(long, default_value = "text")]
        format: String,
        /// Lowest level that fails the check: `note`, `warning`, `error` or `never`.
        #[arg(long, default_value = "error")]
        fail_on: String,
        /// Write the report to this file instead of standard output.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Symbols nothing refers to, most certain first.
    DeadCode,
    /// Where notes no longer match the code, and documentation coverage.
    DocDrift,
    /// Health score per source file, worst first.
    Health,
    /// Files that are both large and frequently changed.
    Hotspots,
    /// Risk of changing a file, or of the uncommitted changes when no file is given.
    Risk { file: Option<String> },
    /// Tests per file, and source files no test reaches.
    Tests,
    /// Tests to run after changing the given files, or after the uncommitted
    /// changes when no file is given, with the commands that run them, for
    /// every mapped language.
    ImpactedTests { files: Vec<String> },
    /// Import an LCOV or Cobertura coverage report and rank the least
    /// covered files by how often they change and how much depends on them.
    Coverage {
        /// Report file. Defaults to `lcov.info`, `coverage.xml` and similar
        /// names in the repository, then to the last imported report.
        #[arg(long)]
        report: Option<PathBuf>,
        /// Number of gaps to list.
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Security pattern findings in Rust source, test code excluded.
    Security {
        /// Lowest level to show: `note`, `warning` or `error`.
        #[arg(long, default_value = "note")]
        level: String,
    },
    /// Refactoring suggestions with evidence and ordered steps.
    Refactor {
        /// Number of suggestions to show.
        #[arg(long, default_value_t = 10)]
        limit: usize,
    },
    /// HTTP endpoints this repository provides and the URL paths it calls.
    Contracts {
        /// Match the contracts of every registered repository against each
        /// other instead of listing this repository's.
        #[arg(long)]
        workspace: bool,
    },
    /// Every registered repository at a glance, and the external packages
    /// two or more of them use.
    Workspace,
    /// Print context for a coding agent's lifecycle hook. Prints nothing and
    /// still exits with status 0 when anything goes wrong.
    Hook {
        #[command(subcommand)]
        event: HookEvent,
    },
    /// List proposals waiting for review.
    Proposals,
    /// Apply a proposal to its note.
    ///
    /// A proposal that retires notes deletes every note it lists, except
    /// those named with `--keep`; the notes kept stay as history.
    Approve {
        id: String,
        /// Vault path of a note of a retire proposal to keep instead of
        /// deleting. Repeat it for each note.
        #[arg(long = "keep", value_name = "NOTE_PATH")]
        keep: Vec<String>,
    },
    /// Discard a proposal; the same change is not proposed again.
    Reject { id: String },
    /// Rename the vault's metadata folder `obsidian/.codewiki`, made by
    /// CodeWiki, to `obsidian/.codelore`. Commit the rename with the notes.
    MigrateVault {
        /// Repository root. Defaults to `--repo`, then the current directory.
        #[arg(value_name = "REPO")]
        path: Option<PathBuf>,
    },
    /// Send a test error report to Sentry, or with `--panic` panic, to check
    /// that reports arrive. Reports must be on: `SENTRY_DSN` set, or a build
    /// that carries a DSN with "Send error reports" turned on.
    #[command(hide = true)]
    SentryTest {
        /// Panic instead of logging an error.
        #[arg(long)]
        panic: bool,
    },
    /// Run the backend HTTP server used by the desktop app and agents.
    Serve {
        /// Address to listen on. Anything but loopback requires CODELORE_TOKEN.
        #[arg(long, default_value = "127.0.0.1")]
        host: std::net::IpAddr,
        /// Port to listen on; 0 picks a free port.
        #[arg(long, default_value_t = 0)]
        port: u16,
    },
    /// Keep coding agents out of chosen folders: CodeLore's hook and tools stay
    /// silent there.
    Agents {
        #[command(subcommand)]
        action: AgentsAction,
    },
}

#[derive(Subcommand)]
enum AgentsAction {
    /// Keep coding agents out of a folder (default: the current folder).
    Off { folder: Option<PathBuf> },
    /// Let coding agents into a folder again (default: the current folder).
    On { folder: Option<PathBuf> },
    /// List the folders kept from coding agents.
    List,
    /// Say whether a folder is kept from coding agents (default: the current
    /// folder).
    Status { folder: Option<PathBuf> },
}

/// `codelore sentry-test`: one report through the same path an error or a
/// panic of the backend takes.
fn sentry_test(panic: bool) -> ExitCode {
    let _telemetry = cl_telemetry::init("sentry-test", log::LevelFilter::Info);
    if !cl_telemetry::sending() {
        eprintln!(
            "error: error reports are off; set {} or turn on \"Send error reports\" in a build that carries a DSN",
            cl_telemetry::DSN_ENV
        );
        return ExitCode::FAILURE;
    }
    log::info!(
        "a breadcrumb before the test report, from {}",
        cl_core::paths::data_dir().display()
    );
    if panic {
        panic!("test panic, sent on request");
    }
    cl_telemetry::send_test_report("codelore sentry-test");
    println!("sent a test report");
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    // Before anything opens a file in the data folders: a user of CodeWiki
    // has them under the old names, which are renamed once here.
    cl_core::paths::move_legacy_folders();
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        // A hook stays silent and succeeds even when its arguments are wrong;
        // `--help` and `--version` still print.
        Err(e) if e.use_stderr() && std::env::args().any(|arg| arg == "hook") => {
            return ExitCode::SUCCESS;
        }
        Err(e) => e.exit(),
    };
    if let Command::Hook { event } = &cli.command {
        let event = *event;
        // A panic must not reach the agent either, as text or as a status.
        std::panic::set_hook(Box::new(|_| {}));
        let _ = std::panic::catch_unwind(|| hook::run(event, &cli.repo));
        return ExitCode::SUCCESS;
    }
    if let Command::SentryTest { panic } = cli.command {
        return sentry_test(panic);
    }
    if let Command::Agents { action } = cli.command {
        return agents::run(action, cli.json);
    }
    // The backend has no console when the app or an agent starts it: it keeps
    // `backend.log`, and prints the same lines when run from a terminal. A
    // command prints only warnings and errors, as it always has. Only the
    // backend sends error reports.
    let serving = matches!(cli.command, Command::Serve { .. });
    let _telemetry = if serving {
        Some(cl_telemetry::init("backend", log::LevelFilter::Info))
    } else {
        cl_core::logs::init_console(log::LevelFilter::Warn);
        None
    };
    // Held until `main` returns: one backend for each data directory.
    let _backend_lock = if serving {
        match serve::lock() {
            Ok(lock) => Some(lock),
            Err(code) => return code,
        }
    } else {
        None
    };
    match commands::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if serving => {
            log::error!("the backend stopped: {e}");
            ExitCode::FAILURE
        }
        Err(e) => {
            // The warnings above keep the whole error; the last line says why
            // in plain words, as the app's banner does.
            eprintln!("error: {}", e.user_message());
            ExitCode::FAILURE
        }
    }
}
