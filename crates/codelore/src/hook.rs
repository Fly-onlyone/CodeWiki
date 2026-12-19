//! The three hooks of a coding agent's lifecycle, `codelore hook ...`, and what they share.

mod tool_use;

use std::path::PathBuf;

use clap::Subcommand;

#[derive(Subcommand, Clone, Copy)]
pub(crate) enum HookEvent {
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
pub(crate) enum HookAgent {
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
pub(super) fn hook_input_up_to(limit: u64) -> Option<serde_json::Value> {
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
pub(super) struct HookPlace {
    /// The folder the session started in.
    pub(super) start: PathBuf,
    /// The folder that holds the wiki: `start` or one above it.
    pub(super) root: PathBuf,
    /// Whether `root` holds a wiki, or is only `start` for want of one.
    pub(super) wiki: bool,
    /// The data folder, with the user's switches.
    pub(super) data: PathBuf,
    /// The folders kept from coding agents.
    pub(super) entries: Vec<PathBuf>,
}

impl HookPlace {
    /// The place of a hook run for the repository at `repo`. `None` when a
    /// hook must say nothing there: the folder cannot be found, it is closed
    /// to coding agents or holds a closed folder, or the list of closed
    /// folders cannot be read. When in doubt, say nothing.
    pub(super) fn of(repo: &std::path::Path) -> Option<Self> {
        Self::at(repo, None)
    }

    /// [`Self::of`], with `cwd`, the folder the host's input says the session
    /// works in, for a host that names no project folder in the environment
    /// (Codex). Without either, the folder the hook runs in.
    pub(super) fn at(repo: &std::path::Path, cwd: Option<&str>) -> Option<Self> {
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
    pub(super) fn in_worktree(&self) -> bool {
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
    let legacy = cw_core::env::legacy_launch();
    let Ok(stop) = cw_wiki::briefing::stop(&place.root, count, seen.as_deref(), legacy) else {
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
    // Started by the plugin of before the rename, through `codewiki`: its
    // orders name that plugin's agents, and a notice follows.
    let legacy = cw_core::env::legacy_launch();
    if let Ok(briefing) = cw_wiki::briefing::brief(&place.root, explain, review, legacy) {
        // An order for a wiki behind the code is given once for a commit:
        // the hook at the end of a turn reads this and does not repeat it.
        // The briefing never reads it, so each new session asks again.
        if let Some(head) = &briefing.ordered_head {
            let _ = cw_core::hook_head::save(data, &place.root, head);
        }
        print!("{}", briefing.text);
    }
    if legacy {
        print!("{}", cw_wiki::briefing::legacy_notice(host));
    }
}

/// What `codelore hook stats` prints: the totals of the local log
/// (`cw_core::hook_log`).
fn stats_hook() {
    print!(
        "{}",
        cw_core::hook_log::stats_text(&cw_core::hook_log::read_all(&cw_core::paths::data_dir()))
    );
}

/// Run a hook for the repository at `repo`.
pub(crate) fn run(event: HookEvent, repo: &std::path::Path) {
    match event {
        HookEvent::SessionStart { agent } => session_start_hook(repo, agent),
        HookEvent::Stop { agent } => stop_hook(repo, agent),
        HookEvent::ToolUse { agent } => tool_use::tool_use_hook(repo, agent),
        HookEvent::Stats => stats_hook(),
    }
}
