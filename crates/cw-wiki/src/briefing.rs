//! The briefing a coding agent is given when it starts a session.
//!
//! It is read from the vault's manifest and one `git` call, never from the
//! index: a session start must not wait on a scan or a backend.

use std::path::{Path, PathBuf};

use cw_core::auto_explain::Count;
use cw_core::{MANIFEST_DIR, Result, VAULT_DIR};
use cw_vault::{VaultMeta, proposal};

use crate::git::head_commit;

/// Name of the vault's home note.
const HOME_NOTE: &str = "_HOME.md";

/// The nearest folder at or above `start` that holds a vault, so a session
/// started in a subfolder still finds the repository's wiki.
pub fn vault_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join(VAULT_DIR).join(MANIFEST_DIR).is_dir())
        .map(Path::to_path_buf)
}

/// The last line of a briefing: which tools read the wiki. It is about the
/// session's own project, so the briefing for another project leaves it out.
const TOOLS_LINE: &str = "The CodeWiki MCP tools `get_overview` (architecture and index status) and `get_context` (what to know before touching a file or symbol) answer from this wiki. Call them before exploring the code by hand.\n";

fn short(commit: &str) -> &str {
    commit.get(..10).unwrap_or(commit)
}

/// What the waiting notes are, for the parentheses of the line about them.
/// Notes that lack only the section about their tests are named when there
/// are some.
fn waiting_parts(waiting: crate::explanations::Counts) -> String {
    let mut parts = format!(
        "{} whose explanation may be behind the code, {} never explained",
        waiting.behind, waiting.unexplained
    );
    if waiting.incomplete > 0 {
        parts.push_str(&format!(
            ", {} without the section about their tests",
            waiting.incomplete
        ));
    }
    parts
}

/// The agent host a briefing is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    ClaudeCode,
    Codex,
}

/// What the line about waiting notes asks of the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Explain {
    /// A fact only.
    Facts,
    /// Launch the plugin agent in the background, one for each batch of
    /// notes, as many notes as the count says.
    ClaudeCode(Count),
    /// Use the `write-notes` skill after the first request, as many notes as
    /// the count says.
    Codex(Count),
}

/// Whether the waiting-notes line orders a batch: only when auto explaining is
/// on, the session starts fresh (`startup`, `resume`, `clear`), it is not in
/// plan mode and not in a linked worktree. `count` is how many notes the user
/// chose (`cw_core::auto_explain::load_count`).
pub fn explain_for(
    host: Host,
    auto_on: bool,
    count: Count,
    source: Option<&str>,
    plan: bool,
    worktree: bool,
) -> Explain {
    let fresh = matches!(source, Some("startup" | "resume" | "clear"));
    if !auto_on || !fresh || plan || worktree {
        return Explain::Facts;
    }
    match host {
        Host::ClaudeCode => Explain::ClaudeCode(count),
        Host::Codex => Explain::Codex(count),
    }
}

/// What the line about waiting proposals asks of the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Review {
    /// Nothing: the line says only how many proposals wait.
    Off,
    /// Launch the plugin's reviewer agent in the background.
    ClaudeCode,
    /// Use the `review-proposals` skill after the first request.
    Codex,
}

/// Whether the briefing orders a review of the waiting proposals: only when
/// the user chose auto review (`mode`, from `cw_core::proposal_review`), the
/// session starts fresh (`startup`, `resume`, `clear`), it is not in plan mode
/// and not in a linked worktree, as for [`explain_for`].
pub fn review_for(
    host: Host,
    mode: cw_core::proposal_review::Mode,
    source: Option<&str>,
    plan: bool,
    worktree: bool,
) -> Review {
    let fresh = matches!(source, Some("startup" | "resume" | "clear"));
    if mode != cw_core::proposal_review::Mode::Auto || !fresh || plan || worktree {
        return Review::Off;
    }
    match host {
        Host::ClaudeCode => Review::ClaudeCode,
        Host::Codex => Review::Codex,
    }
}

/// The order to review the `waiting` proposals that no reviewer held yet, or
/// `None` when `review` orders nothing or none is left to review.
fn review_sentence(review: Review, waiting: usize) -> Option<String> {
    if waiting == 0 {
        return None;
    }
    let proposals = if waiting == 1 {
        "1 proposal".to_string()
    } else {
        format!("{waiting} proposals")
    };
    match review {
        Review::Off => None,
        Review::ClaudeCode => Some(format!(
            "The user turned on auto review: when the user sends their first message, unless you are in plan mode, launch the `codewiki:proposal-reviewer` agent in the background to review the {proposals} that wait, tell the user in one line that it is reviewing wiki proposals, then go on with their request. Do not decide these proposals yourself.\n"
        )),
        Review::Codex => Some(format!(
            "The user turned on auto review: after you finish the user's first request, unless you are in plan mode, review the {proposals} that wait with the `review-proposals` skill, and tell the user in one line how many you approved and how many you held for them.\n"
        )),
    }
}

/// How many plugin agents explain `notes` notes, and what each is told: an
/// agent is lent at most one queue's worth, [`MAX_LIMIT`] notes, so a larger
/// count takes several agents, all launched at once.
///
/// [`MAX_LIMIT`]: crate::explanations::MAX_LIMIT
fn launch_order(notes: usize) -> String {
    let batch = crate::explanations::MAX_LIMIT;
    let agents = notes.div_ceil(batch);
    if agents <= 1 {
        return format!(
            "launch the `codewiki:note-writer` agent in the background to explain up to {notes} waiting notes, stale first, tell the user in one line that it is writing wiki notes"
        );
    }
    let (full, rest) = (notes / batch, notes % batch);
    let share = if rest == 0 {
        format!("tell each to explain {batch} waiting notes")
    } else if full == 1 {
        format!("tell one to explain {batch} waiting notes and the other to explain {rest}")
    } else {
        format!(
            "tell {full} of them to explain {batch} waiting notes each and the last to explain {rest}"
        )
    };
    format!(
        "launch {agents} `codewiki:note-writer` agents in the background at once, in one message, and {share}, stale first; tell the user in one line that {agents} agents are writing wiki notes"
    )
}

/// The order or the fact that ends the line about the `waiting` notes.
fn explain_sentence(explain: Explain, waiting: usize) -> String {
    match explain {
        Explain::Facts => {
            "This line says what waits; write notes when the user asks, or for files you changed."
                .to_string()
        }
        Explain::ClaudeCode(count) => format!(
            "The user turned on auto explaining: when the user sends their first message, unless you are in plan mode, {}, then go on with their request. Do not write these notes yourself.",
            launch_order(count.of(waiting))
        ),
        Explain::Codex(count) => {
            let batch = crate::explanations::MAX_LIMIT;
            let notes = match count {
                Count::All => "every waiting note".to_string(),
                Count::Notes(_) => format!("up to {} waiting notes", count.of(waiting)),
            };
            format!(
                "The user turned on auto explaining: after you finish the user's first request, unless you are in plan mode, explain {notes}, stale first, with the `write-notes` skill, listing {batch} at a time, and tell the user in one line how many you wrote."
            )
        }
    }
}

/// The order that ends the line about a wiki that is behind the code, when
/// no note waits yet: sync it, and explain what waits then. `None` when the
/// line stays a fact.
///
/// Which notes are behind the code, and which describe code that is gone, is
/// only found by a sync. A session that starts after code changed, with every
/// note explained at the last sync, has no waiting note to order a batch
/// for, and without this order nothing would ever start that sync.
fn sync_sentence(explain: Explain) -> Option<String> {
    let batch = crate::explanations::MAX_LIMIT;
    match explain {
        Explain::Facts => None,
        // One agent: how many notes will wait is not known before the sync.
        Explain::ClaudeCode(count) => Some(format!(
            "The user turned on auto explaining: when the user sends their first message, unless you are in plan mode, launch the `codewiki:note-writer` agent in the background to sync the wiki and explain up to {} of the notes that wait after it, tell the user in one line that it is updating the wiki, then go on with their request. Do not sync the wiki or write these notes yourself.",
            count.of(batch)
        )),
        Explain::Codex(count) => {
            let notes = match count {
                Count::All => "every note that waits after it".to_string(),
                Count::Notes(n) => format!("up to {n} of the notes that wait after it"),
            };
            Some(format!(
                "The user turned on auto explaining: after you finish the user's first request, unless you are in plan mode, call `sync_wiki`, then explain {notes}, stale first, with the `write-notes` skill, listing {batch} at a time, and tell the user in one line how many you wrote."
            ))
        }
    }
}

/// A briefing, and what it ordered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Briefing {
    pub text: String,
    /// The commit at `HEAD`, when the briefing orders the agent to bring a
    /// wiki that is behind it up to date: by the order to sync, or by a batch
    /// of notes, whose writers sync first. The hook keeps it
    /// (`cw_core::hook_head`), so that the hook at the end of a turn does
    /// not order the same sync again ([`stop`]).
    pub ordered_head: Option<String>,
}

/// [`brief`], its text alone.
pub fn session_start(root: &Path, explain: Explain, review: Review) -> Result<String> {
    brief(root, explain, review).map(|briefing| briefing.text)
}

/// Plain-text briefing for an agent starting work in the repository at
/// `root`: whether a wiki exists, where its home note is, whether it is
/// behind `HEAD`, how many proposals wait for review, how many notes wait
/// for an explanation, and which tools read it.
///
/// The lines state facts; an agent host adds them to the session as context.
/// The line about waiting notes is a fact too, and says so: an agent that
/// took it as an order would spend its user's allowance on notes at the
/// start of every session. It becomes an order for the batch the user chose
/// only when the user turned auto explaining on (`cw_core::auto_explain`), the session
/// starts fresh (startup, resume, clear), is not in plan mode and is not in a
/// linked worktree; `explain` says which, see [`explain_for`]. The line about
/// a wiki that is behind the code becomes an order in the same cases, when no
/// note waits yet ([`sync_sentence`]).
///
/// The line about proposals is a fact too, unless the user turned on auto
/// review: then `review` adds a line that orders a review of those that wait
/// ([`review_for`]), and nothing when none waits.
pub fn brief(root: &Path, explain: Explain, review: Review) -> Result<Briefing> {
    brief_for(root, explain, review, false)
}

/// [`brief`]. With `other` the lines are facts about the project at `root`
/// for an agent that works in another one (`other_project_briefing`): none
/// names a tool without `repo` or tells the agent to write notes, since
/// nothing of it is the session's to do.
fn brief_for(root: &Path, explain: Explain, review: Review, other: bool) -> Result<Briefing> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let home = vault.join(HOME_NOTE);
    if meta.notes.is_empty() || !home.is_file() {
        return Ok(Briefing {
            text: format!(
                "CodeWiki: no wiki has been generated for this repository yet (its home note would be `{VAULT_DIR}/{HOME_NOTE}`).\n\
                 The CodeWiki MCP tool `sync_wiki` generates it. After that, `get_overview` and `get_context` answer questions about architecture and about single files or symbols.\n"
            ),
            ordered_head: None,
        });
    }
    let mut out = format!(
        "CodeWiki: this repository has a maintained wiki of {} notes in `{VAULT_DIR}/`. Its home note is `{VAULT_DIR}/{HOME_NOTE}`.\n",
        meta.live_notes()
    );
    let waiting = crate::explanations::waiting_counts(root)?;
    let mut ordered_head = None;
    let generated = meta.manifest.last_indexed_commit.as_deref();
    match (generated, head_commit(root)) {
        (_, None) => {
            out.push_str("This folder has no git HEAD, so the wiki cannot be compared with it.\n")
        }
        (at, Some(_)) if !crate::git::vault_is_behind(root, at) => {
            out.push_str("The wiki is up to date with the code at HEAD.\n");
        }
        (at, Some(head)) => {
            out.push_str(&format!(
                "The wiki is stale: it was generated at commit {}, and HEAD is {}.{}",
                at.map_or("unknown", short),
                short(&head),
                if other {
                    " A sync of that project brings it up to date."
                } else {
                    " The MCP tool `sync_wiki` brings it up to date."
                }
            ));
            // With notes waiting, the batch ordered below syncs first.
            if waiting.total() == 0
                && let Some(order) = sync_sentence(explain)
            {
                out.push(' ');
                out.push_str(&order);
            }
            out.push('\n');
            if explain != Explain::Facts {
                ordered_head = Some(head);
            }
        }
    }
    let waiting_proposals: Vec<proposal::Proposal> = proposal::list(&vault)?
        .into_iter()
        .filter(|p| p.status == proposal::ProposalStatus::Pending)
        .collect();
    let pending = waiting_proposals.len();
    // A reviewer already looked at a held proposal and left it for the user:
    // a review is ordered only for the others.
    let unheld = waiting_proposals
        .iter()
        .filter(|p| p.held.is_none())
        .count();
    out.push_str(&format!(
        "Pending proposals: {pending}{}.\n",
        if pending == 0 {
            ""
        } else {
            " (changes to human-edited notes that wait for review; those notes may lag behind the code)"
        }
    ));
    if !other && let Some(order) = review_sentence(review, unheld) {
        out.push_str(&order);
    }
    if waiting.total() > 0 && other {
        out.push_str(&format!(
            "Notes waiting for an explanation: {} ({}).\n",
            waiting.total(),
            waiting_parts(waiting)
        ));
    } else if waiting.total() > 0 {
        out.push_str(&format!(
            "Notes waiting for an explanation: {} ({}). CodeWiki writes each note's facts from the code; what the thing is for and how it works is written by a coding agent, with the MCP tools `list_waiting_notes`, `get_note_brief` and `submit_note`. {}\n",
            waiting.total(),
            waiting_parts(waiting),
            explain_sentence(explain, waiting.total())
        ));
    }
    if !other {
        out.push_str(TOOLS_LINE);
    }
    Ok(Briefing {
        text: out,
        ordered_head,
    })
}

/// The folder a tool call of an agent works in, from the JSON the host pipes
/// to a `PreToolUse` hook: the file the call names (`tool_input.file_path`,
/// `notebook_path`, `path`), else the folder the call runs in (`cwd`), which is
/// all a shell command gives (commands are not parsed). A relative path is
/// read against `cwd`. The folder is the nearest one that exists, canonical;
/// `None` when the input names nothing usable.
pub fn tool_place(input: &serde_json::Value) -> Option<PathBuf> {
    fn text(value: &serde_json::Value) -> Option<&str> {
        value.as_str().filter(|s| !s.trim().is_empty())
    }
    let cwd = text(&input["cwd"]);
    let tool = &input["tool_input"];
    let named = ["file_path", "notebook_path", "path"]
        .iter()
        .find_map(|key| text(&tool[key]));
    // Before any call to the file system: a path on another machine may take
    // seconds to answer, or never, and the hook has a few seconds.
    if cwd.into_iter().chain(named).any(is_remote) {
        return None;
    }
    let path = match named {
        Some(named) if Path::new(named).is_absolute() => PathBuf::from(named),
        Some(named) => PathBuf::from(cwd?).join(named),
        None => PathBuf::from(cwd?),
    };
    path.ancestors()
        .find(|dir| dir.is_dir())?
        .canonicalize()
        .ok()
}

/// Whether `path` names another machine: it starts with two separators
/// (`\\host\share`, `//host/share`, `\\?\UNC\host\share`, `\\.\device`), unless
/// it is a drive in the long form (`\\?\D:\...`).
fn is_remote(path: &str) -> bool {
    let bytes = path.as_bytes();
    let separator = |at: usize| matches!(bytes.get(at), Some(b'\\' | b'/'));
    if !(separator(0) && separator(1)) {
        return false;
    }
    let long_drive = bytes.get(2) == Some(&b'?')
        && separator(3)
        && bytes.get(4).is_some_and(u8::is_ascii_alphabetic)
        && bytes.get(5) == Some(&b':');
    !long_drive
}

/// The root of another project that has a wiki, when `place` lies in one:
/// the vault root of `place`, unless `place` is in the session's own project
/// (`own_root`, which has a wiki or not) or that root is the session's own.
/// Both paths are canonical.
pub fn other_project(place: &Path, own_root: &Path) -> Option<PathBuf> {
    use cw_core::hook_briefed::{folder_key, within};
    if within(place, own_root) {
        return None;
    }
    let root = vault_root(place)?;
    (folder_key(&root) != folder_key(own_root)).then_some(root)
}

/// A path as people read it: no `\\?\` prefix.
fn shown(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

/// Most characters of context a `PreToolUse` hook may add (the host cuts at
/// 10,000); the text stays well under it.
const TOOL_USE_LIMIT: usize = 9_000;

/// What an agent is told when a tool call works in `root`, another project
/// than the session's (`session`): facts only, no order. `facts` is the
/// briefing of `root` without its closing line about tools, which is about
/// the session's own project.
pub fn other_project_text(session: &Path, root: &Path, facts: &str) -> String {
    let (session, root) = (shown(session), shown(root));
    let mut text = format!(
        "CodeWiki: this call works in `{root}`, which is another project than this session's (`{session}`). The lines below describe `{root}`, not the session's project.\n{facts}The CodeWiki MCP tools answer for it when called with `repo` set to `{root}`, for example `get_overview` (architecture and index status) and `get_context` (what to know before touching a file or symbol); without `repo` they answer for the session's project.\n"
    );
    if let Some((end, _)) = text.char_indices().nth(TOOL_USE_LIMIT) {
        text.truncate(end);
    }
    text
}

/// [`other_project_text`] for the project at `root`, read from its vault.
/// `None` when the vault holds no wiki yet (no notes, or no home note): a
/// folder that only has the manifest folder is no project to tell about.
pub fn other_project_briefing(session: &Path, root: &Path) -> Result<Option<String>> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    if meta.notes.is_empty() || !vault.join(HOME_NOTE).is_file() {
        return Ok(None);
    }
    let briefing = brief_for(root, Explain::Facts, Review::Off, true)?;
    Ok(Some(other_project_text(session, root, &briefing.text)))
}

/// What the hook at the end of an agent's turn does ([`stop`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// Say nothing and keep nothing: there is no commit or no wiki, or the
    /// commit at `HEAD` was judged before.
    Silent,
    /// Say nothing, and keep the commit: the wiki is not behind it.
    Judged(String),
    /// Keep the commit, then hold the agent to `reason`: the wiki is behind
    /// the code.
    Order { head: String, reason: String },
}

/// How the order of [`stop`] tells the agent to launch the plugin agents
/// for the notes a sync left waiting. Their number is known only from the
/// sync's answer, so unlike [`launch_order`] this gives the rule, not the
/// shares.
fn stop_launch(count: Count) -> String {
    let batch = crate::explanations::MAX_LIMIT;
    match count {
        Count::Notes(n) if n <= batch => format!(
            "launch the `codewiki:note-writer` agent in the background to explain up to {n} waiting notes, stale first"
        ),
        Count::Notes(n) => format!(
            "launch one `codewiki:note-writer` agent in the background for each {batch} of them, for at most {n} notes in all, at once, in one message, and tell each how many to explain, stale first"
        ),
        Count::All => format!(
            "launch one `codewiki:note-writer` agent in the background for each {batch} of them, at once, in one message, and tell each how many to explain, stale first"
        ),
    }
}

/// What Claude Code's agent is held to at the end of a turn, when the wiki
/// generated at commit `at` is behind `head`.
fn stop_reason(at: Option<&str>, head: &str, count: Count) -> String {
    format!(
        "CodeWiki: the wiki is behind the code (generated at commit {}, HEAD is {}). The user turned on auto explaining: call the MCP tool `sync_wiki` once. If its answer says that notes wait for an explanation, {}. Then tell the user in one line what was done, and stop. Do not write these notes yourself. If `sync_wiki` fails, say so in one line and stop.",
        at.map_or("unknown", short),
        short(head),
        stop_launch(count)
    )
}

/// What the hook at the end of an agent's turn does in the repository at
/// `root`: order a sync when the wiki is behind `HEAD`, once for each commit.
/// `seen` is the commit a hook judged last (`cw_core::hook_head`), and
/// `count` how many notes the user lets a session explain.
///
/// A commit made in the session is the moment the wiki falls behind, and
/// nothing else would start the sync that finds the notes behind the code
/// and removes those of code that is gone: the session-start briefing is
/// over by then. Changes that are not committed order nothing, or every turn
/// of an edit would end in a sync.
///
/// The caller decides whether an order may be given at all (auto explaining,
/// plan mode, a linked worktree, a folder kept from agents); this only reads
/// the vault's manifest and asks git. Its usual answer, [`Stop::Silent`] for
/// a commit seen before, costs one `git` call.
pub fn stop(root: &Path, count: Count, seen: Option<&str>) -> Result<Stop> {
    let Some(head) = head_commit(root) else {
        return Ok(Stop::Silent);
    };
    if seen == Some(head.as_str()) {
        return Ok(Stop::Silent);
    }
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    // A hook never orders the first wiki of a repository.
    if meta.notes.is_empty() || !vault.join(HOME_NOTE).is_file() {
        return Ok(Stop::Silent);
    }
    let generated = meta.manifest.last_indexed_commit.as_deref();
    if !crate::git::vault_is_behind(root, generated) {
        return Ok(Stop::Judged(head));
    }
    Ok(Stop::Order {
        reason: stop_reason(generated, &head, count),
        head,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Option<&str> = Some("startup");
    const FIFTY: Count = Count::Notes(50);

    #[test]
    fn fresh_sessions_get_the_order_of_their_host() {
        for source in ["startup", "resume", "clear"] {
            assert_eq!(
                explain_for(Host::ClaudeCode, true, FIFTY, Some(source), false, false),
                Explain::ClaudeCode(FIFTY)
            );
            assert_eq!(
                explain_for(Host::Codex, true, Count::All, Some(source), false, false),
                Explain::Codex(Count::All)
            );
        }
    }

    #[test]
    fn everything_else_gets_the_facts() {
        for source in [Some("compact"), Some("fork"), Some("other"), None] {
            assert_eq!(
                explain_for(Host::ClaudeCode, true, FIFTY, source, false, false),
                Explain::Facts,
                "{source:?}"
            );
        }
        assert_eq!(
            explain_for(Host::Codex, true, FIFTY, START, true, false),
            Explain::Facts
        );
        assert_eq!(
            explain_for(Host::Codex, true, FIFTY, START, false, true),
            Explain::Facts
        );
        assert_eq!(
            explain_for(Host::ClaudeCode, false, FIFTY, START, false, false),
            Explain::Facts
        );
    }

    #[test]
    fn a_batch_that_fits_one_agent_launches_one() {
        let text = explain_sentence(Explain::ClaudeCode(Count::Notes(20)), 7);
        assert!(
            text.contains("launch the `codewiki:note-writer` agent in the background to explain up to 7 waiting notes"),
            "{text}"
        );
        let text = explain_sentence(Explain::ClaudeCode(Count::Notes(20)), 218);
        assert!(text.contains("up to 20 waiting notes"), "{text}");
        assert!(text.contains("plan mode") && text.contains("Do not write these notes yourself."));
    }

    #[test]
    fn a_larger_batch_launches_one_agent_for_each_twenty() {
        let text = explain_sentence(Explain::ClaudeCode(FIFTY), 218);
        assert!(
            text.contains("launch 3 `codewiki:note-writer` agents in the background at once, in one message, and tell 2 of them to explain 20 waiting notes each and the last to explain 10"),
            "{text}"
        );
        let text = explain_sentence(Explain::ClaudeCode(Count::All), 218);
        assert!(
            text.contains("launch 11 `codewiki:note-writer` agents")
                && text.contains(
                    "tell 10 of them to explain 20 waiting notes each and the last to explain 18"
                ),
            "{text}"
        );
        let text = explain_sentence(Explain::ClaudeCode(Count::Notes(100)), 218);
        assert!(
            text.contains("launch 5 `codewiki:note-writer` agents")
                && text.contains("tell each to explain 20 waiting notes"),
            "{text}"
        );
        let text = explain_sentence(Explain::ClaudeCode(Count::All), 30);
        assert!(
            text.contains("launch 2 `codewiki:note-writer` agents")
                && text
                    .contains("tell one to explain 20 waiting notes and the other to explain 10"),
            "{text}"
        );
    }

    #[test]
    fn a_wiki_behind_the_code_is_synced_by_one_agent() {
        assert_eq!(sync_sentence(Explain::Facts), None);
        let text = sync_sentence(Explain::ClaudeCode(Count::Notes(5))).unwrap();
        assert!(
            text.contains("launch the `codewiki:note-writer` agent in the background to sync the wiki and explain up to 5 of the notes that wait after it"),
            "{text}"
        );
        assert!(
            text.contains("unless you are in plan mode")
                && text.contains("then go on with their request")
                && text.contains("Do not sync the wiki or write these notes yourself."),
            "{text}"
        );
        // One agent is lent at most one queue's worth, whatever the count.
        for count in [FIFTY, Count::All, Count::Notes(20)] {
            let text = sync_sentence(Explain::ClaudeCode(count)).unwrap();
            assert!(
                text.contains("explain up to 20 of the notes that wait after it"),
                "{text}"
            );
            assert!(!text.contains("agents"), "{text}");
        }
    }

    #[test]
    fn codex_syncs_a_wiki_behind_the_code_itself() {
        let text = sync_sentence(Explain::Codex(FIFTY)).unwrap();
        assert!(
            text.contains(
                "call `sync_wiki`, then explain up to 50 of the notes that wait after it"
            ) && text.contains("`write-notes`")
                && text.contains("listing 20 at a time")
                && text.contains("unless you are in plan mode"),
            "{text}"
        );
        assert!(!text.contains("note-writer"), "{text}");
        let text = sync_sentence(Explain::Codex(Count::All)).unwrap();
        assert!(
            text.contains("explain every note that waits after it"),
            "{text}"
        );
    }

    #[test]
    fn the_order_at_the_end_of_a_turn_syncs_first_and_launches_by_the_answer() {
        let head = "4b27e8200b1234567890";
        let text = stop_reason(Some("fd47a17d1e0987654321"), head, Count::Notes(20));
        assert!(
            text.starts_with(
                "CodeWiki: the wiki is behind the code (generated at commit fd47a17d1e, HEAD is 4b27e8200b)."
            ),
            "{text}"
        );
        assert!(
            text.contains("call the MCP tool `sync_wiki` once. If its answer says that notes wait for an explanation, launch the `codewiki:note-writer` agent in the background to explain up to 20 waiting notes, stale first. Then tell the user in one line what was done, and stop."),
            "{text}"
        );
        assert!(
            text.contains("Do not write these notes yourself.")
                && text.ends_with("If `sync_wiki` fails, say so in one line and stop."),
            "{text}"
        );
        // A count above one agent's queue, and every note.
        let text = stop_reason(None, head, FIFTY);
        assert!(text.contains("generated at commit unknown"), "{text}");
        assert!(
            text.contains("launch one `codewiki:note-writer` agent in the background for each 20 of them, for at most 50 notes in all, at once, in one message"),
            "{text}"
        );
        let text = stop_reason(None, head, Count::All);
        assert!(
            text.contains(
                "for each 20 of them, at once, in one message, and tell each how many to explain"
            ),
            "{text}"
        );
        assert!(!text.contains("at most"), "{text}");
        assert_eq!(text.lines().count(), 1);
    }

    #[test]
    fn codex_explains_the_count_itself_in_batches() {
        let text = explain_sentence(Explain::Codex(FIFTY), 218);
        assert!(
            text.contains("explain up to 50 waiting notes")
                && text.contains("listing 20 at a time"),
            "{text}"
        );
        let text = explain_sentence(Explain::Codex(Count::All), 218);
        assert!(text.contains("explain every waiting note"), "{text}");
        assert!(!text.contains("note-writer"), "{text}");
    }

    /// A folder that holds a vault, as `vault_root` knows it.
    fn project(root: &Path) {
        std::fs::create_dir_all(root.join(VAULT_DIR).join(MANIFEST_DIR)).unwrap();
    }

    #[test]
    fn a_tool_call_works_where_the_file_it_names_is() {
        let dir = tempfile::tempdir().unwrap();
        let (src, other) = (dir.path().join("src"), dir.path().join("other"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(src.join("lib.rs"), "").unwrap();
        let (src, other) = (src.canonicalize().unwrap(), other.canonicalize().unwrap());
        let cwd = other.to_string_lossy().into_owned();
        let at = |tool: serde_json::Value| {
            tool_place(&serde_json::json!({ "cwd": cwd, "tool_input": tool }))
        };
        let file = src.join("lib.rs").to_string_lossy().into_owned();
        // A file, its folder, or a file not made yet: the folder it is in.
        assert_eq!(
            at(serde_json::json!({ "file_path": file })),
            Some(src.clone())
        );
        assert_eq!(
            at(serde_json::json!({ "notebook_path": src.join("n.ipynb") })),
            Some(src.clone())
        );
        assert_eq!(
            at(serde_json::json!({ "path": src.join("a").join("b.rs") })),
            Some(src.clone())
        );
        assert_eq!(at(serde_json::json!({ "path": &src })), Some(src.clone()));
        // The file wins over the path, a relative one is read against `cwd`.
        assert_eq!(
            at(serde_json::json!({ "file_path": file, "path": &other })),
            Some(src.clone())
        );
        let up = serde_json::json!({ "cwd": &src, "tool_input": { "file_path": "../other/x.rs" } });
        assert_eq!(tool_place(&up), Some(other.clone()));
        // A shell tool, or a search without a path, works where it runs.
        assert_eq!(
            at(serde_json::json!({ "command": "ls ../src" })),
            Some(other.clone())
        );
        assert_eq!(at(serde_json::json!({ "path": "" })), Some(other.clone()));
    }

    #[test]
    fn an_input_without_a_place_gives_none() {
        for input in [
            serde_json::json!({}),
            serde_json::json!("text"),
            serde_json::json!({ "tool_input": { "command": "ls" } }),
            // A relative path with no `cwd` to read it against.
            serde_json::json!({ "tool_input": { "file_path": "a.rs" } }),
            serde_json::json!({ "cwd": "", "tool_input": {} }),
        ] {
            assert_eq!(tool_place(&input), None, "{input}");
        }
    }

    #[test]
    fn only_a_place_in_another_project_with_a_wiki_counts() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let (own, other, bare) = (base.join("own"), base.join("other"), base.join("bare"));
        for folder in [&own, &other, &bare, &other.join("deep"), &own.join("sub")] {
            std::fs::create_dir_all(folder).unwrap();
        }
        project(&own);
        project(&other);
        // Another project, from any folder in it.
        assert_eq!(
            other_project(&other.join("deep"), &own),
            Some(other.clone())
        );
        assert_eq!(other_project(&other, &own), Some(other.clone()));
        // Its own project, and a folder in it, never.
        assert_eq!(other_project(&own, &own), None);
        assert_eq!(other_project(&own.join("sub"), &own), None);
        // A project with a wiki of its own inside the session's project is
        // part of it.
        project(&own.join("sub"));
        assert_eq!(other_project(&own.join("sub"), &own), None);
        // No wiki, no briefing.
        assert_eq!(other_project(&bare, &own), None);
        // The session may be in a project with no wiki.
        assert_eq!(other_project(&other, &bare), Some(other.clone()));
    }

    #[test]
    fn the_text_for_another_project_states_facts_and_names_the_repo() {
        let facts = "CodeWiki: this repository has a maintained wiki of 12 notes in `obsidian/`. Its home note is `obsidian/_HOME.md`.\nThe wiki is up to date with the code at HEAD.\n";
        let text = other_project_text(
            Path::new(r"\\?\D:\work\session"),
            Path::new(r"\\?\D:\work\other"),
            facts,
        );
        let mut lines = text.lines();
        assert_eq!(
            lines.next().unwrap(),
            r"CodeWiki: this call works in `D:\work\other`, which is another project than this session's (`D:\work\session`). The lines below describe `D:\work\other`, not the session's project."
        );
        assert!(text.contains(facts), "{text}");
        let last = text.lines().last().unwrap();
        assert!(
            last.starts_with(r"The CodeWiki MCP tools answer for it when called with `repo` set to `D:\work\other`")
                && last.contains("`get_overview`")
                && last.contains("`get_context`"),
            "{last}"
        );
        // Nothing orders: this project is not the session's.
        for order in [
            "note-writer",
            "launch",
            "auto explaining",
            "Call them",
            "You must",
        ] {
            assert!(!text.contains(order), "{order}: {text}");
        }
        // The host cuts at 10,000 characters.
        let long = other_project_text(Path::new("a"), Path::new("b"), &"x".repeat(20_000));
        assert!(long.chars().count() <= TOOL_USE_LIMIT);
    }

    #[test]
    fn a_path_on_another_machine_is_no_place() {
        for path in [
            r"\\host\share\a.rs",
            "//host/share/a.rs",
            r"\\?\UNC\host\share",
            r"\\.\pipe\x",
        ] {
            assert!(is_remote(path), "{path}");
            let input = serde_json::json!({ "cwd": path, "tool_input": {} });
            assert_eq!(tool_place(&input), None, "{path}");
        }
        for path in [r"\\?\D:\work", r"D:\work", "/tmp/x", "a/b", r"\x"] {
            assert!(!is_remote(path), "{path}");
        }
    }
}
