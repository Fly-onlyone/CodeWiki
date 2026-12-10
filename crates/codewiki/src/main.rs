//! CodeWiki command line.

mod serve;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use cw_core::proposal_review::{self, Mode};
use cw_core::{Result, VAULT_DIR};
use cw_vault::{VaultMeta, proposal};
use cw_wiki::{explanations, service};

#[derive(Parser)]
#[command(
    name = "codewiki",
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
        /// Address to listen on. Anything but loopback requires CODEWIKI_TOKEN.
        #[arg(long, default_value = "127.0.0.1")]
        host: std::net::IpAddr,
        /// Port to listen on; 0 picks a free port.
        #[arg(long, default_value_t = 0)]
        port: u16,
    },
    /// Keep coding agents out of chosen folders: CodeWiki's hook and tools stay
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

/// Run `codewiki agents`. A list that cannot be read is reported, never
/// overwritten, and every action then fails.
fn agents(action: AgentsAction, json: bool) -> ExitCode {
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

#[derive(Subcommand, Clone, Copy)]
enum HookEvent {
    /// Briefing for an agent starting a session in this repository: whether
    /// a wiki exists, whether it is stale, and which tools read it.
    SessionStart {
        /// The agent host that runs the hook.
        #[arg(long, value_enum, default_value = "claude-code")]
        agent: HookAgent,
    },
    /// At the end of an agent's turn: when auto explaining is on and the
    /// wiki is behind a commit made since, hold the agent to a sync, once
    /// for each commit. Says nothing in every other case.
    Stop {
        /// The agent host that runs the hook.
        #[arg(long, value_enum, default_value = "claude-code")]
        agent: HookAgent,
    },
    /// Before a file or shell tool call of an agent: when the call works in
    /// another project that has a wiki, say so once for each agent of the
    /// session (Claude Code only); at the agent's first edit of a file of its
    /// own project, say what the wiki's note says about it; at its first
    /// search, remind it of the search tools. Says nothing in every other
    /// case.
    ToolUse {
        /// The agent host that runs the hook.
        #[arg(long, value_enum, default_value = "claude-code")]
        agent: HookAgent,
    },
    /// Print how many cards, one-line notes and reminders the tool-use hook
    /// gave, with their size and time, from its local log.
    Stats,
}

/// The agent host that runs a hook.
#[derive(Clone, Copy, clap::ValueEnum)]
enum HookAgent {
    ClaudeCode,
    Codex,
}

/// The JSON an agent host pipes to a hook, or `None` when there is none:
/// stdin is a terminal, empty, not JSON, or does not arrive within a second.
/// The read runs on a helper thread so a host that keeps stdin open cannot
/// hold the session start.
fn hook_input() -> Option<serde_json::Value> {
    hook_input_up_to(64 * 1024)
}

/// [`hook_input`] with room for `limit` bytes. A hook before a tool call
/// receives the whole call, a file's new text included, and text cut short is
/// no JSON.
fn hook_input_up_to(limit: u64) -> Option<serde_json::Value> {
    use std::io::{IsTerminal, Read};
    if std::io::stdin().is_terminal() {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let (drained_tx, drained_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin();
        let mut buf = Vec::new();
        let _ = Read::by_ref(&mut stdin).take(limit).read_to_end(&mut buf);
        let over = buf.len() as u64 >= limit;
        let _ = tx.send(buf);
        if over {
            // Read on, and throw it away: the host writes the whole input,
            // and how it takes a pipe that closed under its write is not
            // known here.
            let _ = std::io::copy(&mut stdin, &mut std::io::sink());
            let _ = drained_tx.send(());
        }
    });
    let buf = rx.recv_timeout(std::time::Duration::from_secs(1)).ok()?;
    if buf.len() as u64 >= limit {
        // Too long to be read as it is; wait for the rest to be taken, as
        // long as the hook's time allows.
        let _ = drained_rx.recv_timeout(std::time::Duration::from_secs(3));
        return None;
    }
    serde_json::from_slice(&buf).ok()
}

/// Where a hook runs.
struct HookPlace {
    /// The folder the session started in.
    start: PathBuf,
    /// The folder that holds the wiki: `start` or one above it.
    root: PathBuf,
    /// Whether `root` holds a wiki, or is only `start` for want of one.
    wiki: bool,
    /// The data folder, with the user's switches.
    data: PathBuf,
    /// The folders kept from coding agents.
    entries: Vec<PathBuf>,
}

impl HookPlace {
    /// The place of a hook run for the repository at `repo`. `None` when a
    /// hook must say nothing there: the folder cannot be found, it is closed
    /// to coding agents or holds a closed folder, or the list of closed
    /// folders cannot be read. When in doubt, say nothing.
    fn of(repo: &std::path::Path) -> Option<Self> {
        Self::at(repo, None)
    }

    /// [`Self::of`], with `cwd`, the folder the host's input says the session
    /// works in, for a host that names no project folder in the environment
    /// (Codex). Without either, the folder the hook runs in.
    fn at(repo: &std::path::Path, cwd: Option<&str>) -> Option<Self> {
        // Claude Code runs hooks from wherever the session started; it names
        // the project folder in the environment.
        let start = if repo == std::path::Path::new(".") {
            let named = std::env::var_os("CLAUDE_PROJECT_DIR")
                .filter(|dir| !dir.is_empty())
                .map(PathBuf::from);
            let cwd = cwd
                // Never looked up on another machine: the host may wait
                // seconds for it.
                .filter(|dir| !dir.trim().is_empty() && !cw_wiki::briefing::is_remote(dir))
                .map(PathBuf::from)
                .filter(|dir| dir.is_absolute());
            named.or(cwd).unwrap_or_else(|| repo.to_path_buf())
        } else {
            repo.to_path_buf()
        };
        let start = start.canonicalize().ok()?;
        let vault = cw_wiki::briefing::vault_root(&start);
        let wiki = vault.is_some();
        let root = vault.unwrap_or_else(|| start.clone());
        let data = cw_core::paths::data_dir();
        let entries = cw_core::agents_off::load(&data).ok()?;
        if cw_core::agents_off::blocking(&entries, &start).is_some()
            || cw_core::agents_off::blocking(&entries, &root).is_some()
        {
            return None;
        }
        Some(Self {
            start,
            root,
            wiki,
            data,
            entries,
        })
    }

    /// Whether the session works in a linked git worktree. The session's
    /// own folder is asked first: a worktree inside the main checkout, with
    /// no vault of its own, finds the main checkout's vault as its root.
    fn in_worktree(&self) -> bool {
        cw_wiki::git::is_linked_worktree(&self.start)
            || (self.root != self.start && cw_wiki::git::is_linked_worktree(&self.root))
    }
}

/// At the end of an agent's turn in the repository at `repo`: hold the
/// agent to a sync when the wiki is behind a commit, once for each commit
/// (`cw_wiki::briefing::stop`). It prints the JSON that makes Claude Code go
/// on with a reason, and nothing in every other case: auto explaining is
/// off, the host piped nothing in, the agent is already held by an order
/// (`stop_hook_active`), plan mode, a linked worktree, a folder closed to
/// agents, no wiki, or a commit that was judged before. Every failure is
/// swallowed, and a commit that cannot be kept is not ordered for, or every
/// turn would end in the same order.
fn stop_hook(repo: &std::path::Path, agent: HookAgent) {
    // Only Claude Code has this hook; what another host would make of the
    // answer is not known.
    if !matches!(agent, HookAgent::ClaudeCode) {
        return;
    }
    let Some(place) = HookPlace::of(repo) else {
        return;
    };
    if !cw_core::auto_explain::load(&place.data) {
        return;
    }
    let Some(input) = hook_input().filter(serde_json::Value::is_object) else {
        return;
    };
    if input["stop_hook_active"] == true || input["permission_mode"] == "plan" {
        return;
    }
    use cw_wiki::briefing::Stop;
    let seen = cw_core::hook_head::load(&place.data, &place.root);
    let count = cw_core::auto_explain::load_count(&place.data);
    let Ok(stop) = cw_wiki::briefing::stop(&place.root, count, seen.as_deref()) else {
        return;
    };
    // The usual answer is known by now, at the cost of one git call.
    if stop == Stop::Silent || place.in_worktree() {
        return;
    }
    match stop {
        Stop::Silent => {}
        Stop::Judged(head) => {
            let _ = cw_core::hook_head::save(&place.data, &place.root, &head);
        }
        Stop::Order { head, reason } => {
            if cw_core::hook_head::save(&place.data, &place.root, &head).is_ok() {
                println!(
                    "{}",
                    serde_json::json!({ "decision": "block", "reason": reason })
                );
            }
        }
    }
}

/// Before a tool call of an agent in the session that started in `repo`. Two
/// things, each for each agent of the session (`cw_core::hook_briefed`):
///
/// 1. Claude Code only: when the call works in another project that has a
///    wiki, tell the agent what CodeWiki knows of it ([`other_project_hook`]).
/// 2. Both hosts, in the session's own project when it has a wiki and the
///    owner's switch is on (`cw_core::agent_facts`): at the agent's first edit
///    of a file, a card of what the wiki's note says about it, and at its first
///    search a reminder of the search tools ([`own_project_hook`]).
///
/// Everything that is not a plain yes is silence: input that is no JSON object,
/// a call with no session, a folder kept from coding agents, a switch that is
/// off, a state that cannot be kept (or every call would say it again), and
/// any error. It never refuses a call and never opens the index. The cheapest
/// checks come first: a call that neither edits nor searches, on a host with
/// no other-project briefing, ends before any file is read.
fn tool_use_hook(repo: &std::path::Path, agent: HookAgent) {
    let started = std::time::Instant::now();
    let host = host_of(agent);
    // Without the host's project folder Claude Code's own project cannot be
    // told from another. Codex names none: its session works in the folder
    // its input names as `cwd`.
    if host == cw_wiki::briefing::Host::ClaudeCode
        && repo == std::path::Path::new(".")
        && std::env::var_os("CLAUDE_PROJECT_DIR").is_none_or(|dir| dir.is_empty())
    {
        return;
    }
    let Some(input) = hook_input_up_to(8 * 1024 * 1024).filter(serde_json::Value::is_object) else {
        return;
    };
    let Some(session) = input["session_id"].as_str().filter(|id| !id.is_empty()) else {
        return;
    };
    let call = OwnCall::of(host, &input);
    if host == cw_wiki::briefing::Host::Codex && call == OwnCall::Other {
        return;
    }
    let cwd = match host {
        cw_wiki::briefing::Host::Codex => input["cwd"].as_str(),
        cw_wiki::briefing::Host::ClaudeCode => None,
    };
    // This also says nothing when the session's own folder is kept.
    let Some(own) = HookPlace::at(repo, cwd) else {
        return;
    };
    if host == cw_wiki::briefing::Host::ClaudeCode
        && let Some(place) = cw_wiki::briefing::tool_place(&input)
        && let Some(root) = cw_wiki::briefing::other_project(&place, &own.root)
    {
        other_project_hook(&own, &input, session, &root);
        return;
    }
    if call != OwnCall::Other {
        own_project_hook(&own, host, &input, session, call, started);
    }
}

fn host_of(agent: HookAgent) -> cw_wiki::briefing::Host {
    match agent {
        HookAgent::ClaudeCode => cw_wiki::briefing::Host::ClaudeCode,
        HookAgent::Codex => cw_wiki::briefing::Host::Codex,
    }
}

/// Print `text` as the context a `PreToolUse` hook adds to the call: the JSON
/// both Claude Code and Codex read.
fn print_context(text: &str) {
    println!(
        "{}",
        serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "additionalContext": text,
            }
        })
    );
}

/// The call works in `root`, another project than the session's `own`: when it
/// has a wiki and was not judged before for this agent, tell the agent what
/// CodeWiki knows of it. Silent for a folder kept from coding agents, a state
/// that cannot be kept, a root another hook of the same moment kept first, a
/// linked worktree, and any error. No git call is made before the last two
/// checks.
fn other_project_hook(
    own: &HookPlace,
    input: &serde_json::Value,
    session: &str,
    root: &std::path::Path,
) {
    if cw_core::agents_off::blocking(&own.entries, root).is_some() {
        return;
    }
    use cw_core::hook_briefed::{agent_key, mark, seen};
    let agent = agent_key(input["agent_id"].as_str());
    if seen(&own.data, session, agent, root) {
        return;
    }
    // Kept before the git calls and before the briefing, which may be slow:
    // a call that is judged silent, or a briefing that takes long, must not be
    // paid for again at every tool call.
    if !matches!(mark(&own.data, session, agent, root), Ok(true))
        || cw_wiki::git::is_linked_worktree(root)
    {
        return;
    }
    // A session in a linked worktree that touches the main checkout it was
    // made from works in the same repository.
    let key = cw_core::hook_briefed::folder_key;
    let of_this_repository = [&own.start, &own.root].into_iter().any(|folder| {
        cw_wiki::git::main_checkout(folder).is_some_and(|main| key(&main) == key(root))
    });
    if of_this_repository {
        return;
    }
    let Ok(Some(text)) = cw_wiki::briefing::other_project_briefing(&own.root, root) else {
        return;
    };
    print_context(&text);
}

/// What a tool call is to the own-project part of the hook, told from the
/// input alone, before any file is read.
#[derive(Debug, Clone, PartialEq, Eq)]
enum OwnCall {
    /// It edits these files (paths as the call wrote them).
    Edit(Vec<String>),
    /// It searches (`cw_wiki::briefing::is_search`).
    Search,
    /// Anything else.
    Other,
}

impl OwnCall {
    fn of(host: cw_wiki::briefing::Host, input: &serde_json::Value) -> Self {
        let paths = cw_wiki::briefing::edit_paths(host, input);
        if !paths.is_empty() {
            Self::Edit(paths)
        } else if cw_wiki::briefing::is_search(input) {
            Self::Search
        } else {
            Self::Other
        }
    }
}

/// What the hook has to say about the session's own project, and what to log
/// for it.
struct Facts {
    text: String,
    /// One entry for each card, line or reminder in `text`: its kind, its
    /// characters, and whether the backend's part arrived.
    parts: Vec<(cw_core::hook_log::Kind, usize, cw_core::hook_log::Part)>,
}

/// A call that edits or searches in the session's own project, which has a
/// wiki, with the switch of `cw_core::agent_facts` read first and the
/// session's state read once: an edit of a file gets the card of its note
/// (once for each file and agent, three cards at most in one call, then one
/// line each once the agent has had fifteen), and the first search of an
/// agent gets the reminder of the search tools (once for each agent). A
/// project with no wiki gets nothing, and nothing is kept for it.
fn own_project_hook(
    own: &HookPlace,
    host: cw_wiki::briefing::Host,
    input: &serde_json::Value,
    session: &str,
    call: OwnCall,
    started: std::time::Instant,
) {
    if !own.wiki || !cw_core::agent_facts::allowed(&own.data) {
        return;
    }
    let agent = cw_core::hook_briefed::agent_key(input["agent_id"].as_str());
    let kept = cw_core::hook_briefed::kept(&own.data, session, agent);
    let facts = match call {
        OwnCall::Edit(paths) => edit_facts(own, input, session, agent, &kept, &paths),
        OwnCall::Search => search_facts(own, host, input, session, agent, &kept),
        OwnCall::Other => None,
    };
    let Some(facts) = facts else {
        return;
    };
    print_context(&facts.text);
    // After the answer, and a failure changes nothing: the log is for the owner.
    let millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let entries: Vec<_> = facts
        .parts
        .iter()
        .map(|&(kind, chars, part)| cw_core::hook_log::Entry {
            host: host.name(),
            kind,
            chars,
            millis,
            part,
        })
        .collect();
    let _ = cw_core::hook_log::record(&own.data, &entries);
}

/// The reminder of the search tools, when `agent` was not given it yet and the
/// search works in the session's own project. It is kept before it is said,
/// so a state that cannot be kept says nothing.
fn search_facts(
    own: &HookPlace,
    host: cw_wiki::briefing::Host,
    input: &serde_json::Value,
    session: &str,
    agent: &str,
    kept: &cw_core::hook_briefed::Kept,
) -> Option<Facts> {
    use cw_core::hook_briefed::{SEARCH, update, within};
    if kept.search_seen() {
        return None;
    }
    // Where the search looks: the folder it names, else where it runs.
    let place = cw_wiki::briefing::tool_place(input)?;
    if !within(&place, &own.root) {
        return None;
    }
    let first = update(&own.data, session, agent, |now| {
        if now.search_seen() {
            (Vec::new(), false)
        } else {
            (vec![SEARCH.to_string()], true)
        }
    });
    if !matches!(first, Ok(true)) {
        return None;
    }
    let text = cw_wiki::briefing::search_reminder(host);
    let parts = vec![(
        cw_core::hook_log::Kind::Reminder,
        text.chars().count(),
        cw_core::hook_log::Part::Skipped,
    )];
    Some(Facts { text, parts })
}

/// A file the call edits, with what the wiki of its project says about it.
struct Edited {
    file: PathBuf,
    /// The project that holds the file and its vault.
    root: PathBuf,
    rel: String,
    /// `None`: no note describes the file.
    found: Option<cw_wiki::briefing::FileNote>,
}

/// The cards and lines for the files `paths` that the call edits. Files that
/// are outside the session's project, in a folder kept from agents, in the
/// vault, or already dealt with (`kept`) get nothing. A file no note describes
/// gets nothing and is kept as such, so that its next edits end at the state
/// check. Which file gets a card, a line or waits is chosen again under the
/// session's lock, from the state as it is then, and kept in one write.
fn edit_facts(
    own: &HookPlace,
    input: &serde_json::Value,
    session: &str,
    agent: &str,
    kept: &cw_core::hook_briefed::Kept,
    paths: &[String],
) -> Option<Facts> {
    use cw_core::hook_briefed::{CARD, LINE, NONE, update, value, within};
    use cw_wiki::briefing::{
        CARDS_PER_CALL, FULL_CARDS, LINES_PER_CALL, OwnWiki, in_vault, repo_path, resolve_file,
        vault_root,
    };
    let cwd = input["cwd"].as_str();
    let mut wikis: std::collections::HashMap<PathBuf, std::result::Result<Option<OwnWiki>, ()>> =
        Default::default();
    // How many files with a note this call may speak of, by the state as read:
    // the files past it stay unmarked and wait for their next edit.
    let room = if kept.cards() < FULL_CARDS {
        CARDS_PER_CALL
    } else {
        LINES_PER_CALL
    };
    let mut edited: Vec<Edited> = Vec::new();
    for raw in paths {
        let Some(file) = resolve_file(raw, cwd) else {
            continue;
        };
        // A file of another project is that project's briefing, not a card.
        if !within(&file, &own.root) {
            continue;
        }
        let Some(root) = file.parent().and_then(vault_root) else {
            continue;
        };
        if cw_core::agents_off::blocking(&own.entries, &root).is_some() {
            continue;
        }
        let Some(rel) = repo_path(&root, &file) else {
            continue;
        };
        // The wiki itself: no note describes it, and the wiki is not read.
        if in_vault(&rel) || kept.file_seen(&file) || edited.iter().any(|e| e.file == file) {
            continue;
        }
        let with_note = edited.iter().filter(|e| e.found.is_some()).count();
        let wiki = wikis
            .entry(root.clone())
            .or_insert_with(|| OwnWiki::open(&root).map_err(|_| ()));
        // A wiki that cannot be read now may be read at the next edit.
        let Ok(wiki) = wiki else {
            continue;
        };
        let found = wiki.as_ref().and_then(|wiki| wiki.file_note(&rel));
        if found.is_some() && with_note >= room {
            continue;
        }
        edited.push(Edited {
            file,
            root,
            rel,
            found,
        });
    }
    if edited.is_empty() {
        return None;
    }
    // Kept before the backend is asked, which may take its whole budget: a
    // call must not be paid for again at the next tool call. A state that
    // cannot be kept, the lock included, says nothing, or every call would
    // say it again.
    let (cards, lines) = update(&own.data, session, agent, |now| {
        let mut given = now.cards();
        let (mut values, mut cards, mut lines) = (Vec::new(), Vec::new(), Vec::new());
        for (at, e) in edited.iter().enumerate() {
            // Dealt with by a hook of a parallel call since the state was read.
            if now.file_seen(&e.file) {
                continue;
            }
            if e.found.is_none() {
                values.push(value(NONE, &e.file));
            } else if given < FULL_CARDS {
                if cards.len() < CARDS_PER_CALL {
                    values.push(value(CARD, &e.file));
                    cards.push(at);
                    given += 1;
                }
            } else if lines.len() < LINES_PER_CALL {
                values.push(value(LINE, &e.file));
                lines.push(at);
            }
        }
        (values, (cards, lines))
    })
    .ok()?;
    if cards.is_empty() && lines.is_empty() {
        return None;
    }
    let cards: Vec<&Edited> = cards.iter().map(|&at| &edited[at]).collect();
    let lines: Vec<&Edited> = lines.iter().map(|&at| &edited[at]).collect();
    use cw_core::hook_log::{Kind, Part};
    let (importers, asked) = if cards.is_empty() || backend_skipped(own, &cards) {
        (vec![None; cards.len()], false)
    } else {
        let items = cards
            .iter()
            .map(|e| (e.root.clone(), e.rel.clone()))
            .collect();
        (
            importers_from_backend(items, cw_wiki::briefing::BACKEND_BUDGET),
            true,
        )
    };
    let mut texts = Vec::new();
    let mut parts = Vec::new();
    for (edited, importers) in cards.iter().zip(&importers) {
        let Some(found) = &edited.found else {
            continue;
        };
        let text = cw_wiki::briefing::card_text(&cw_wiki::briefing::Card {
            file: &edited.rel,
            note: &found.note,
            text: &found.text,
            stale: found.stale,
            others: &found.others,
            importers: importers.as_ref(),
        });
        let part = match (asked, importers) {
            (false, _) => Part::Skipped,
            (true, Some(_)) => Part::Yes,
            (true, None) => Part::No,
        };
        parts.push((Kind::Card, text.chars().count(), part));
        texts.push(text);
    }
    for edited in &lines {
        let Some(found) = &edited.found else {
            continue;
        };
        let text = cw_wiki::briefing::line_text(&edited.rel, &found.note, &found.text);
        parts.push((Kind::Line, text.chars().count(), Part::Skipped));
        texts.push(text);
    }
    Some(Facts {
        text: texts.join("\n\n"),
        parts,
    })
}

/// Whether the backend's part of a card is not asked for: the session works
/// in a linked git worktree, a card is of a file of one, or the backend that
/// is named is on another machine (it does not see this machine's folders).
/// The last is told from `CODEWIKI_URL` and the app's settings, with no
/// network call; a backend named by a loopback address is this machine's.
fn backend_skipped(own: &HookPlace, cards: &[&Edited]) -> bool {
    own.in_worktree()
        || cards.iter().any(|e| {
            e.root != own.root && e.root != own.start && cw_wiki::git::is_linked_worktree(&e.root)
        })
        || cw_client::named_url().is_some_and(|url| !cw_client::is_loopback_url(&url))
}

/// Who imports each file `items` (the project's folder and the path below it),
/// from the backend that already runs, within `budget` in all. Finds a backend
/// and never starts one. A file whose answer did not arrive in time, or at all,
/// has `None`.
fn importers_from_backend(
    items: Vec<(PathBuf, String)>,
    budget: std::time::Duration,
) -> Vec<Option<cw_wiki::briefing::Importers>> {
    let count = items.len();
    let mut found = vec![None; count];
    let (tx, rx) = std::sync::mpsc::channel();
    // A thread of its own: the lookup may wait on a socket for seconds, and the
    // process ends when the hook has answered.
    std::thread::spawn(move || backend_worker(&items, &tx));
    let deadline = std::time::Instant::now() + budget;
    let mut answered = 0;
    while answered < count {
        let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) else {
            break;
        };
        // A closed channel is a worker that gave up: nothing more will come.
        let Ok((at, importers)) = rx.recv_timeout(left) else {
            break;
        };
        found[at] = importers;
        answered += 1;
    }
    found
}

/// The work of [`importers_from_backend`]: find the backend, find the project
/// in its list, and ask for the context of each file. [`backend_skipped`] has
/// ruled out a backend on another machine before.
fn backend_worker(
    items: &[(PathBuf, String)],
    tx: &std::sync::mpsc::Sender<(usize, Option<cw_wiki::briefing::Importers>)>,
) {
    let Ok(Some(backend)) = cw_client::Backend::find() else {
        return;
    };
    let Ok(listing) = backend.get("/v1/repos") else {
        return;
    };
    for (at, (root, rel)) in items.iter().enumerate() {
        let Some(id) = listed_id(&listing, root) else {
            continue;
        };
        let route = format!("/v1/repos/{id}/context?target={}", cw_client::encode(rel));
        if let Ok(context) = backend.get(&route) {
            let _ = tx.send((at, cw_wiki::briefing::importers_of(&context)));
        }
    }
}

/// The id of the project at `root` in the backend's `GET /v1/repos` answer.
/// Nothing is added to the list.
fn listed_id(listing: &serde_json::Value, root: &std::path::Path) -> Option<String> {
    use cw_core::hook_briefed::folder_key;
    let wanted = folder_key(root);
    listing
        .as_array()?
        .iter()
        .find(|repo| {
            repo["path"].as_str().is_some_and(|listed| {
                let listed = std::path::Path::new(listed);
                folder_key(listed) == wanted
                    || listed
                        .canonicalize()
                        .is_ok_and(|real| folder_key(&real) == wanted)
            })
        })
        .and_then(|repo| repo["id"].as_str().map(str::to_string))
}

/// What `codewiki hook stats` prints: the totals of the local log
/// (`cw_core::hook_log`).
fn stats_hook() {
    print!(
        "{}",
        cw_core::hook_log::stats_text(&cw_core::hook_log::read_all(&cw_core::paths::data_dir()))
    );
}

/// Print the session-start briefing for the repository at `repo`. Every
/// failure is swallowed: a hook must never break the agent's session.
fn session_start_hook(repo: &std::path::Path, agent: HookAgent) {
    // A folder closed to coding agents gets no briefing, nor one that holds
    // a closed folder, and neither does any run where the list cannot be
    // read.
    let Some(place) = HookPlace::of(repo) else {
        return;
    };
    let data = &place.data;
    use cw_wiki::briefing::{Explain, Host, Review, explain_for, review_for};
    let host = match agent {
        HookAgent::ClaudeCode => Host::ClaudeCode,
        HookAgent::Codex => Host::Codex,
    };
    let auto_on = cw_core::auto_explain::load(data);
    let review_mode = cw_core::proposal_review::load_in(data);
    // What the host pipes in only decides whether to order a batch or a
    // review: with both off, stdin is not read at all.
    let input = if auto_on || review_mode == cw_core::proposal_review::Mode::Auto {
        hook_input().unwrap_or(serde_json::Value::Null)
    } else {
        serde_json::Value::Null
    };
    let source = input["source"].as_str();
    // Claude Code may leave `permission_mode` out; the order itself tells the
    // agent to skip it in plan mode.
    let plan = input["permission_mode"] == "plan";
    // Only a session that would be ordered needs the git call.
    let count = cw_core::auto_explain::load_count(data);
    let mut explain = explain_for(host, auto_on, count, source, plan, false);
    if explain != Explain::Facts && place.in_worktree() {
        explain = Explain::Facts;
    }
    let mut review = review_for(host, review_mode, source, plan, false);
    if review != Review::Off && place.in_worktree() {
        review = Review::Off;
    }
    if let Ok(briefing) = cw_wiki::briefing::brief(&place.root, explain, review) {
        // An order for a wiki behind the code is given once for a commit:
        // the hook at the end of a turn reads this and does not repeat it.
        // The briefing never reads it, so each new session asks again.
        if let Some(head) = &briefing.ordered_head {
            let _ = cw_core::hook_head::save(data, &place.root, head);
        }
        print!("{}", briefing.text);
    }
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

/// Print a result encoded with `serde_json::to_string_pretty`.
fn print_json(encoded: serde_json::Result<String>) -> Result<()> {
    let text = encoded.map_err(|e| cw_core::Error::external("encoding the result", e))?;
    println!("{text}");
    Ok(())
}

fn run(cli: Cli) -> Result<()> {
    if let Command::Serve { host, port } = cli.command {
        return serve::run(host, port);
    }
    let root = cli
        .repo
        .canonicalize()
        .map_err(|e| cw_core::Error::io(&cli.repo, e))?;
    let vault = root.join(VAULT_DIR);
    // The settings the backend keeps apply here too, under the environment:
    // an embedder chosen in the app is the one this program uses.
    let settings = cw_core::settings::Resolved::load(&cw_core::paths::data_dir());
    cw_wiki::semantic::configure(&settings);
    match cli.command {
        Command::Init | Command::Update => {
            let mut report = service::update(&root)?;
            // Only after an update that succeeded, as in the backend. The
            // mode the app set: with approve everything on, a proposal the
            // update made does not wait here either, and the report does not
            // count it as waiting.
            if proposal_review::load() == Mode::ApproveAll {
                let approved = approve_everything(&root);
                report.mark_approved(approved.into_iter().filter_map(|done| done.note_path));
            }
            print_report(&report, cli.json)?;
            if !report.approved.is_empty() && !cli.json {
                println!(
                    "Approved {} proposals (approve everything is on).",
                    report.approved.len()
                );
            }
            Ok(())
        }
        Command::Reindex => {
            let mut index = service::open_index(&root)?;
            let facts = service::reindex(&root, &mut index)?;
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
        Command::Status => {
            let index = service::open_index(&root)?;
            let meta = VaultMeta::load(&vault)?;
            let pending = proposal::list(&vault)?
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
            println!("stale: {}", service::is_stale(&root)?);
            Ok(())
        }
        Command::Search { query, kind, limit } => {
            let index = service::open_index(&root)?;
            let hits = index.search(&query, kind.as_deref(), limit)?;
            if cli.json {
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
        Command::Symbol { name } => {
            let index = service::open_index(&root)?;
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
        Command::Decisions { new } => {
            if let Some(title) = new {
                let path = cw_wiki::decisions::create(&root, &title)?;
                println!("created {VAULT_DIR}/{path}");
                return Ok(());
            }
            let index = service::open_index(&root)?;
            for d in cw_wiki::decisions::list(&root, &index)? {
                let flag = if d.stale { "  STALE" } else { "" };
                println!("[{}]{flag}  {} — {}", d.status, d.path, d.title);
                for reason in &d.stale_reasons {
                    println!("      {reason}");
                }
            }
            Ok(())
        }
        Command::Why { target } => {
            let index = service::open_index(&root)?;
            let why = cw_wiki::decisions::why(&root, &index, &target)?;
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
        Command::AgentDocs => {
            let index = service::open_index(&root)?;
            let changed = cw_wiki::agentdocs::apply(&root, &index)?;
            if changed.is_empty() {
                println!("briefing already up to date");
            }
            for file in changed {
                println!("updated {file}");
            }
            Ok(())
        }
        Command::Check {
            format,
            fail_on,
            output,
        } => {
            let threshold = match fail_on.as_str() {
                "never" => None,
                other => Some(cw_wiki::ci::Level::parse(other).ok_or_else(|| {
                    cw_core::Error::invalid(format!(
                        "unknown --fail-on value '{other}'; use note, warning, error or never"
                    ))
                })?),
            };
            let index = service::open_index(&root)?;
            let findings = cw_wiki::ci::check(&root, &index)?;
            let gate = threshold.unwrap_or(cw_wiki::ci::Level::Error);
            let report = match format.as_str() {
                "text" => cw_wiki::ci::to_text(&findings),
                "sarif" => serde_json::to_string_pretty(&cw_wiki::ci::to_sarif(&findings))
                    .unwrap_or_default(),
                "junit" => cw_wiki::ci::to_junit(&findings, gate),
                other => {
                    return Err(cw_core::Error::invalid(format!(
                        "unknown --format value '{other}'; use text, sarif or junit"
                    )));
                }
            };
            match output {
                Some(path) => {
                    std::fs::write(&path, report).map_err(|e| cw_core::Error::io(&path, e))?
                }
                None => print!("{report}"),
            }
            if threshold.is_some_and(|level| cw_wiki::ci::fails(&findings, level)) {
                return Err(cw_core::Error::invalid(format!(
                    "check failed: findings at or above '{fail_on}'"
                )));
            }
            Ok(())
        }
        Command::DeadCode => {
            let index = service::open_index(&root)?;
            for d in cw_wiki::health::dead_code(&index)? {
                println!(
                    "{:?}  {}:{}  {} ({}, {} lines) — {}",
                    d.certainty, d.file, d.line, d.qualified, d.kind, d.lines, d.reason
                );
            }
            Ok(())
        }
        Command::DocDrift => {
            let index = service::open_index(&root)?;
            let report = cw_wiki::health::doc_drift(&root, &index)?;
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
        Command::Health => {
            let index = service::open_index(&root)?;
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
        Command::Hotspots => {
            let index = service::open_index(&root)?;
            let intel = cw_wiki::gitintel::load(&index)?;
            for h in cw_wiki::gitintel::hotspots(&index, &intel, 25)? {
                println!(
                    "{:>5.1}  {:>4} commits  {:>5} lines  bus {}  {}",
                    h.score, h.commits, h.lines, h.bus_factor, h.path
                );
            }
            Ok(())
        }
        Command::Risk { file } => {
            let index = service::open_index(&root)?;
            let intel = cw_wiki::gitintel::load(&index)?;
            match file {
                Some(file) => {
                    let risk =
                        cw_wiki::gitintel::file_risk(&index, &intel, &file.replace('\\', "/"))?;
                    println!("{} — {:?} ({}/100)", risk.path, risk.level, risk.score);
                    for reason in &risk.reasons {
                        println!("  - {reason}");
                    }
                }
                None => {
                    let changed = cw_wiki::gitintel::working_tree_changes(&root);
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
        Command::Tests => {
            let index = service::open_index(&root)?;
            let mut map = cw_wiki::testmap::test_map(&root, &index)?;
            if let Ok(meta) = VaultMeta::load(&vault) {
                cw_wiki::suites::name_notes(&meta, &mut map.test_files, &mut []);
            }
            if cli.json {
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
        Command::ImpactedTests { files } => {
            let index = service::open_index(&root)?;
            let changed = if files.is_empty() {
                cw_wiki::gitintel::working_tree_changes(&root)
            } else {
                files
            };
            let mut impact = cw_wiki::testmap::impacted_tests(&root, &index, &changed)?;
            if let Ok(meta) = VaultMeta::load(&vault) {
                cw_wiki::suites::name_notes(&meta, &mut [], &mut impact.test_files);
            }
            if cli.json {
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
        Command::Coverage { report, limit } => {
            let index = service::open_index(&root)?;
            let fresh = match &report {
                Some(path) => {
                    // A path is relative to where the command runs, not to `--repo`.
                    let path = std::path::absolute(path).unwrap_or_else(|_| path.clone());
                    Some(cw_wiki::coverage::import(&root, &index, Some(&path))?)
                }
                None => match cw_wiki::coverage::import(&root, &index, None) {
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
            if cli.json {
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
        Command::Security { level } => {
            let floor = cw_wiki::ci::Level::parse(&level).ok_or_else(|| {
                cw_core::Error::invalid(format!(
                    "unknown --level value '{level}'; use note, warning or error"
                ))
            })?;
            let index = service::open_index(&root)?;
            let mut findings = cw_wiki::security::scan(&root, &index)?;
            findings.retain(|f| f.level >= floor);
            if cli.json {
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
        Command::Refactor { limit } => {
            let index = service::open_index(&root)?;
            let mut plan = cw_wiki::refactor::plan(&index)?;
            plan.truncate(limit);
            if cli.json {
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
        Command::Contracts { workspace: true } => {
            let all = cw_server::workspace::workspace_contracts(&cw_core::paths::data_dir())?;
            if cli.json {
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
                let mut servers: Vec<&str> =
                    link.providers.iter().map(|p| p.repo.as_str()).collect();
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
        Command::Contracts { workspace: false } => {
            let index = service::open_index(&root)?;
            let found = cw_wiki::contracts::scan(&root, &index)?;
            if cli.json {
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
        Command::Workspace => {
            let view = cw_server::workspace::workspace(&cw_core::paths::data_dir())?;
            if cli.json {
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
        Command::Hook { .. } => unreachable!("handled before the repository is resolved"),
        Command::Proposals => {
            for p in proposal::list(&vault)? {
                println!("{} [{:?}] {} — {}", p.id, p.status, p.note_path, p.reason);
            }
            Ok(())
        }
        Command::Approve { id, keep } => {
            // Retire proposals and an agent's text go through the same
            // steps as in the backend.
            let p = explanations::approve_keeping(&root, &id, &keep)?;
            println!("applied {} to {}", p.id, p.note_path);
            Ok(())
        }
        Command::Reject { id } => {
            let p = explanations::reject(&root, &id)?;
            println!("rejected {}", p.id);
            Ok(())
        }
        Command::Serve { .. } | Command::SentryTest { .. } | Command::Agents { .. } => {
            unreachable!("handled before the repository is resolved")
        }
    }
}

/// `codewiki sentry-test`: one report through the same path an error or a
/// panic of the backend takes.
fn sentry_test(panic: bool) -> ExitCode {
    let _telemetry = cw_telemetry::init("sentry-test", log::LevelFilter::Info);
    if !cw_telemetry::sending() {
        eprintln!(
            "error: error reports are off; set {} or turn on \"Send error reports\" in a build that carries a DSN",
            cw_telemetry::DSN_ENV
        );
        return ExitCode::FAILURE;
    }
    log::info!(
        "a breadcrumb before the test report, from {}",
        cw_core::paths::data_dir().display()
    );
    if panic {
        panic!("test panic, sent on request");
    }
    cw_telemetry::send_test_report("codewiki sentry-test");
    println!("sent a test report");
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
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
        let _ = std::panic::catch_unwind(|| match event {
            HookEvent::SessionStart { agent } => session_start_hook(&cli.repo, agent),
            HookEvent::Stop { agent } => stop_hook(&cli.repo, agent),
            HookEvent::ToolUse { agent } => tool_use_hook(&cli.repo, agent),
            HookEvent::Stats => stats_hook(),
        });
        return ExitCode::SUCCESS;
    }
    if let Command::SentryTest { panic } = cli.command {
        return sentry_test(panic);
    }
    if let Command::Agents { action } = cli.command {
        return agents(action, cli.json);
    }
    // The backend has no console when the app or an agent starts it: it keeps
    // `backend.log`, and prints the same lines when run from a terminal. A
    // command prints only warnings and errors, as it always has. Only the
    // backend sends error reports.
    let serving = matches!(cli.command, Command::Serve { .. });
    let _telemetry = if serving {
        Some(cw_telemetry::init("backend", log::LevelFilter::Info))
    } else {
        cw_core::logs::init_console(log::LevelFilter::Warn);
        None
    };
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if serving => {
            log::error!("the backend stopped: {e}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::report_text;

    #[test]
    fn report_breaks_the_lint_warnings_down_one_line_a_rule() {
        let report = cw_wiki::Report {
            lint_warnings: 4,
            lint_rules: vec![
                cw_wiki::LintRuleCount {
                    rule: "length".into(),
                    count: 3,
                    notes: vec!["01-Core/a.md".into(), "01-Core/b.md".into()],
                    more: 1,
                },
                cw_wiki::LintRuleCount {
                    rule: "mermaid-placement".into(),
                    count: 1,
                    notes: vec!["01-Core/c.md".into()],
                    more: 0,
                },
            ],
            ..Default::default()
        };
        let text = report_text(&report);
        assert!(
            text.contains(
                "lint warnings: 4\n  length: 3 (01-Core/a.md, 01-Core/b.md and 1 more)\n  mermaid-placement: 1 (01-Core/c.md)\nlinks resolved"
            ),
            "{text}"
        );
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["lint_rules"][1]["rule"], "mermaid-placement");
        assert!(
            !report_text(&cw_wiki::Report::default()).contains("  length"),
            "no rule, no line"
        );
    }

    #[test]
    fn report_names_incomplete_notes_only_when_there_are_some() {
        let mut report = cw_wiki::Report {
            unexplained: 2,
            ..Default::default()
        };
        let text = report_text(&report);
        assert!(text.contains("not explained yet: 2\n"), "{text}");
        assert!(!text.contains("their tests"), "{text}");

        report.incomplete = 3;
        let text = report_text(&report);
        assert!(
            text.contains("not explained yet: 2\nwithout the section about their tests: 3\n"),
            "{text}"
        );
        assert!(text.contains("/codewiki:write-notes"), "{text}");

        // Only incomplete notes wait: the agent is still pointed at.
        let only = cw_wiki::Report {
            incomplete: 1,
            ..Default::default()
        };
        assert!(report_text(&only).contains("/codewiki:write-notes"));
        assert!(!report_text(&cw_wiki::Report::default()).contains("/codewiki:write-notes"));
    }
}
