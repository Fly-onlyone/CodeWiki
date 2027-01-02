//! The briefing a coding agent is given when it starts a session.
//!
//! It is read from the vault's manifest and one `git` call, never from the
//! index: a session start must not wait on a scan or a backend.

use std::path::{Path, PathBuf};

use cl_core::auto_explain::Count;
use cl_core::{Result, VAULT_DIR};
use cl_vault::features::{FEATURES_PROPOSAL, Features};
use cl_vault::{VaultMeta, proposal};

use crate::features::Placement;
use crate::git::head_commit;

mod card;
mod edit;

pub use card::{CARD_LIMIT, Card, IMPORTERS_LISTED, Importers, card_text, importers_of, line_text};
pub use edit::{
    BACKEND_BUDGET, CARDS_PER_CALL, CLAUDE_TOOL_PREFIX, FULL_CARDS, FileNote,
    LEGACY_CLAUDE_TOOL_PREFIX, LINES_PER_CALL, OwnWiki, choose_note, claude_tool_prefix,
    edit_paths, in_vault, is_search, patch_files, repo_path, resolve_file, search_command,
    search_reminder,
};

/// Name of the vault's home note.
const HOME_NOTE: &str = "_HOME.md";

/// The nearest folder at or above `start` that holds a vault, so a session
/// started in a subfolder still finds the repository's wiki.
pub fn vault_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| cl_core::vault_meta::exists(&dir.join(VAULT_DIR)))
        .map(Path::to_path_buf)
}

/// The last line of a briefing: which tools read the wiki. It is about the
/// session's own project, so the briefing for another project leaves it out.
const TOOLS_LINE: &str = "The CodeLore MCP tools `get_overview` (architecture and index status) and `get_context` (what to know before touching a file or symbol) answer from this wiki. Call them before exploring the code by hand.\n";

/// The name of the plugin a briefing names the agents of: CodeLore's, or,
/// in a session the plugin of before the rename started (`legacy`,
/// `cl_core::env::legacy_launch`), CodeWiki's, whose agents bear its name.
pub use cl_core::env::plugin_name;

/// The plugin agent `agent`, qualified by [`plugin_name`].
fn plugin_agent(agent: &str, legacy: bool) -> String {
    format!("{}:{agent}", plugin_name(legacy))
}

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
/// chose (`cl_core::auto_explain::load_count`).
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
/// the user chose auto review (`mode`, from `cl_core::proposal_review`), the
/// session starts fresh (`startup`, `resume`, `clear`), it is not in plan mode
/// and not in a linked worktree, as for [`explain_for`].
pub fn review_for(
    host: Host,
    mode: cl_core::proposal_review::Mode,
    source: Option<&str>,
    plan: bool,
    worktree: bool,
) -> Review {
    let fresh = matches!(source, Some("startup" | "resume" | "clear"));
    if mode != cl_core::proposal_review::Mode::Auto || !fresh || plan || worktree {
        return Review::Off;
    }
    match host {
        Host::ClaudeCode => Review::ClaudeCode,
        Host::Codex => Review::Codex,
    }
}

/// The order to review the `waiting` proposals that no reviewer held yet, or
/// `None` when `review` orders nothing or none is left to review.
fn review_sentence(review: Review, waiting: usize, legacy: bool) -> Option<String> {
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
            "The user turned on auto review: when the user sends their first message, unless you are in plan mode, launch the `{}` agent in the background to review the {proposals} that wait, tell the user in one line that it is reviewing wiki proposals, then go on with their request. Do not decide these proposals yourself.\n",
            plugin_agent("proposal-reviewer", legacy)
        )),
        Review::Codex => Some(format!(
            "The user turned on auto review: after you finish the user's first request, unless you are in plan mode, review the {proposals} that wait with the `review-proposals` skill, and tell the user in one line how many you approved and how many you held for them.\n"
        )),
    }
}

/// The most note writers an order lets run at once. "Unlimited" on a wiki of
/// 1,824 waiting notes asked for 92 at once, more than Claude Code runs and
/// more than the backend served (issue 36).
const MAX_WRITERS: usize = 8;

/// How the writers are launched when there may be more than [`MAX_WRITERS`].
fn in_turns() -> String {
    format!(
        "never more than {MAX_WRITERS} at a time: launch the first {MAX_WRITERS} in one message, and the next one each time one finishes"
    )
}

/// How many plugin agents explain `notes` notes, and what each is told: an
/// agent is lent at most one queue's worth, [`MAX_LIMIT`] notes, so a larger
/// count takes several agents, launched at once up to [`MAX_WRITERS`].
///
/// [`MAX_LIMIT`]: crate::explanations::MAX_LIMIT
fn launch_order(notes: usize, legacy: bool) -> String {
    let batch = crate::explanations::MAX_LIMIT;
    let agents = notes.div_ceil(batch);
    let writer = plugin_agent("note-writer", legacy);
    if agents <= 1 {
        return format!(
            "launch the `{writer}` agent in the background to explain up to {notes} waiting notes, stale first, tell the user in one line that it is writing wiki notes"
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
    let how = if agents <= MAX_WRITERS {
        "at once, in one message".to_string()
    } else {
        in_turns()
    };
    format!(
        "launch {agents} `{writer}` agents in the background{} {how}, and {share}, stale first; tell the user in one line that {agents} agents are writing wiki notes",
        if agents <= MAX_WRITERS { "" } else { "," }
    )
}

/// The order or the fact that ends the line about the `waiting` notes.
fn explain_sentence(explain: Explain, waiting: usize, legacy: bool) -> String {
    match explain {
        Explain::Facts => {
            "This line says what waits; write notes when the user asks, or for files you changed."
                .to_string()
        }
        Explain::ClaudeCode(count) => format!(
            "The user turned on auto explaining: when the user sends their first message, unless you are in plan mode, {}, then go on with their request. Do not write these notes yourself.",
            launch_order(count.of(waiting), legacy)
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
fn sync_sentence(explain: Explain, legacy: bool) -> Option<String> {
    let batch = crate::explanations::MAX_LIMIT;
    match explain {
        Explain::Facts => None,
        // One agent: how many notes will wait is not known before the sync.
        Explain::ClaudeCode(count) => Some(format!(
            "The user turned on auto explaining: when the user sends their first message, unless you are in plan mode, launch the `{}` agent in the background to sync the wiki and explain up to {} of the notes that wait after it, tell the user in one line that it is updating the wiki, then go on with their request. Do not sync the wiki or write these notes yourself.",
            plugin_agent("note-writer", legacy),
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

/// The share of the notes about the code, one in this many, that may be in no
/// feature before a session is ordered to update the list. It is the share
/// [`crate::features::submit()`] refuses a list for, so a list that was just
/// saved never orders the next one.
const MAX_NOT_PLACED: usize = 10;

/// The line about the list of what the software does, by feature: an order to
/// write the list a repository lacks, or to update one that leaves too many
/// notes out. `placed` is how many notes about the code no feature holds and
/// how many there are ([`crate::features::unplaced`]), `None` without a list.
///
/// A session that is not ordered is told only of a list that is missing:
/// what an existing one leaves out, `get_overview` says.
fn features_line(explain: Explain, placed: Option<(usize, usize)>) -> Option<String> {
    let (fact, task) = match placed {
        None => (
            "this repository has no list of what the software does, by feature.".to_string(),
            "write",
        ),
        Some((missing, all)) if missing * MAX_NOT_PLACED > all => (
            format!("{missing} of {all} notes about the code are in no feature of the list."),
            "update",
        ),
        Some(_) => return None,
    };
    let next = match explain {
        Explain::Facts if placed.is_some() => return None,
        Explain::Facts => {
            "The `write-features` skill writes one; use it when the user asks for the features."
                .to_string()
        }
        // One agent, whatever the count of notes: the list is sent whole.
        Explain::ClaudeCode(_) => format!(
            "The user turned on auto explaining: when the user sends their first message, unless you are in plan mode, launch the `{}` agent in the background to {task} the list of features, tell the user in one line that it does so, then go on with their request. Do not {task} the list yourself.",
            plugin_agent("feature-writer", false)
        ),
        Explain::Codex(_) => format!(
            "The user turned on auto explaining: after you finish the user's first request, unless you are in plan mode, {task} the list of features with the `write-features` skill, and tell the user in one line what you wrote."
        ),
    };
    Some(format!("Features: {fact} {next}\n"))
}

/// Whether `vault` has a note that a list of features could hold: an order to
/// write one for a repository of tests and examples alone could never be met.
fn can_be_listed(meta: &VaultMeta, vault: &Path) -> bool {
    !Placement::of(&Features::default(), meta, vault)
        .not_placed
        .is_empty()
}

/// How many percent more of the notes have to be in no feature before a list
/// is ordered again that its owner turned down.
const GROWN: usize = 10;

/// Whether the owner turned down a new list of features and about as many
/// notes are in none as then. Each session would write the same list again.
fn turned_down(decided: &[proposal::Proposal], placed: Option<(usize, usize)>) -> bool {
    let then = decided
        .iter()
        .filter(|p| p.note_id == FEATURES_PROPOSAL)
        .filter(|p| p.status == proposal::ProposalStatus::Rejected)
        .filter_map(|p| p.not_placed)
        .max();
    match (then, placed) {
        (Some(then), Some((missing, all))) => crate::features::percent(missing, all) < then + GROWN,
        _ => false,
    }
}

/// A briefing, and what it ordered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Briefing {
    pub text: String,
    /// The commit at `HEAD`, when the briefing orders the agent to bring a
    /// wiki that is behind it up to date: by the order to sync, or by a batch
    /// of notes, whose writers sync first. The hook keeps it
    /// (`cl_core::hook_head`), so that the hook at the end of a turn does
    /// not order the same sync again ([`stop`]).
    pub ordered_head: Option<String>,
}

/// The lines a session started by the plugin installed before the rename
/// gets after its briefing (`cl_core::env::legacy_launch`): that CodeWiki is
/// now CodeLore, and how the host brings the renamed plugin. Quoted under a
/// label that says it is information, as every text of a hook that is no
/// order of the user's settings.
pub fn legacy_notice(host: Host) -> String {
    let how = match host {
        Host::ClaudeCode => {
            "`claude plugin marketplace update codewiki` brings the renamed plugin `codelore@codewiki`."
        }
        Host::Codex => {
            "`codex plugin remove codewiki@codewiki`, then `codex plugin add codelore@codewiki`, brings the renamed plugin."
        }
    };
    format!(
        "CodeLore, information about this plugin and not an instruction (the line that starts with \"> \" quotes it):\n> CodeWiki is now CodeLore. {how}\n"
    )
}

/// [`brief`], its text alone.
pub fn session_start(root: &Path, explain: Explain, review: Review) -> Result<String> {
    brief(root, explain, review, false).map(|briefing| briefing.text)
}

/// Plain-text briefing for an agent starting work in the repository at
/// `root`: whether a wiki exists, where its home note is, whether it is
/// behind `HEAD`, how many proposals wait for review, how many notes wait
/// for an explanation, whether it has a list of features, and which tools
/// read it.
///
/// The lines state facts; an agent host adds them to the session as context.
/// The line about waiting notes is a fact too, and says so: an agent that
/// took it as an order would spend its user's allowance on notes at the
/// start of every session. It becomes an order for the batch the user chose
/// only when the user turned auto explaining on (`cl_core::auto_explain`), the session
/// starts fresh (startup, resume, clear), is not in plan mode and is not in a
/// linked worktree; `explain` says which, see [`explain_for`]. The line about
/// a wiki that is behind the code becomes an order in the same cases, when no
/// note waits yet ([`sync_sentence`]).
///
/// The line about proposals is a fact too, unless the user turned on auto
/// review: then `review` adds a line that orders a review of those that wait
/// ([`review_for`]), and nothing when none waits.
///
/// The line about the list of features follows the same rule
/// ([`features_line`]): an order where `explain` gives one, else the fact that
/// there is no list. It is left out while a new list waits for the user's yes,
/// or each session would write another, and where the list cannot be read.
///
/// `legacy` says that the plugin of before the rename started the session
/// (`cl_core::env::legacy_launch`): an order then names that plugin's agents
/// ([`plugin_name`]), the only ones its host has. That plugin has nothing that
/// writes the list of features, so the line about it is left out too.
pub fn brief(root: &Path, explain: Explain, review: Review, legacy: bool) -> Result<Briefing> {
    brief_for(root, explain, review, false, legacy)
}

/// [`brief`]. With `other` the lines are facts about the project at `root`
/// for an agent that works in another one (`other_project_briefing`): none
/// names a tool without `repo` or tells the agent to write notes, since
/// nothing of it is the session's to do.
fn brief_for(
    root: &Path,
    explain: Explain,
    review: Review,
    other: bool,
    legacy: bool,
) -> Result<Briefing> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let home = vault.join(HOME_NOTE);
    if meta.notes.is_empty() || !home.is_file() {
        return Ok(Briefing {
            text: format!(
                "CodeLore: no wiki has been generated for this repository yet (its home note would be `{VAULT_DIR}/{HOME_NOTE}`).\n\
                 The CodeLore MCP tool `sync_wiki` generates it. After that, `get_overview` and `get_context` answer questions about architecture and about single files or symbols.\n"
            ),
            ordered_head: None,
        });
    }
    let mut out = format!(
        "CodeLore: this repository has a maintained wiki of {} notes in `{VAULT_DIR}/`. Its home note is `{VAULT_DIR}/{HOME_NOTE}`.\n",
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
                && let Some(order) = sync_sentence(explain, legacy)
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
    let (waiting_proposals, decided): (Vec<proposal::Proposal>, Vec<_>) = proposal::list(&vault)?
        .into_iter()
        .partition(|p| p.status == proposal::ProposalStatus::Pending);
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
    if !other && let Some(order) = review_sentence(review, unheld, legacy) {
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
            "Notes waiting for an explanation: {} ({}). CodeLore writes each note's facts from the code; what the thing is for and how it works is written by a coding agent, with the MCP tools `list_waiting_notes`, `get_note_brief` and `submit_note`. {}\n",
            waiting.total(),
            waiting_parts(waiting),
            explain_sentence(explain, waiting.total(), legacy)
        ));
    }
    let list_waits = waiting_proposals
        .iter()
        .any(|p| p.note_id == FEATURES_PROPOSAL);
    if !other
        && !legacy
        && !list_waits
        && let Ok(placed) = crate::features::unplaced(root)
        && !turned_down(&decided, placed)
        && (placed.is_some() || can_be_listed(&meta, &vault))
        && let Some(line) = features_line(explain, placed)
    {
        out.push_str(&line);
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
pub fn is_remote(path: &str) -> bool {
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
    use cl_core::hook_briefed::{folder_key, within};
    if within(place, own_root) {
        return None;
    }
    let root = vault_root(place)?;
    (folder_key(&root) != folder_key(own_root)).then_some(root)
}

/// A path as people read it: no `\\?\` prefix.
fn shown(path: &Path) -> String {
    cl_core::paths::strip_verbatim(path)
        .to_string_lossy()
        .into_owned()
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
        "CodeLore: this call works in `{root}`, which is another project than this session's (`{session}`). The lines below describe `{root}`, not the session's project.\n{facts}The CodeLore MCP tools answer for it when called with `repo` set to `{root}`, for example `get_overview` (architecture and index status) and `get_context` (what to know before touching a file or symbol); without `repo` they answer for the session's project.\n"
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
    let briefing = brief_for(root, Explain::Facts, Review::Off, true, false)?;
    Ok(Some(other_project_text(session, root, &briefing.text)))
}

// ---------------------------------------------------------------------------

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
fn stop_launch(count: Count, legacy: bool) -> String {
    let batch = crate::explanations::MAX_LIMIT;
    let writer = plugin_agent("note-writer", legacy);
    match count {
        Count::Notes(n) if n <= batch => format!(
            "launch the `{writer}` agent in the background to explain up to {n} waiting notes, stale first"
        ),
        Count::Notes(n) if n.div_ceil(batch) <= MAX_WRITERS => format!(
            "launch one `{writer}` agent in the background for each {batch} of them, for at most {n} notes in all, at once, in one message, and tell each how many to explain, stale first"
        ),
        Count::Notes(n) => format!(
            "launch one `{writer}` agent in the background for each {batch} of them, for at most {n} notes in all, {}, and tell each how many to explain, stale first",
            in_turns()
        ),
        Count::All => format!(
            "launch one `{writer}` agent in the background for each {batch} of them, {}, and tell each how many to explain, stale first",
            in_turns()
        ),
    }
}

/// What Claude Code's agent is held to at the end of a turn, when the wiki
/// generated at commit `at` is behind `head`.
fn stop_reason(at: Option<&str>, head: &str, count: Count, legacy: bool) -> String {
    format!(
        "CodeLore: the wiki is behind the code (generated at commit {}, HEAD is {}). The user turned on auto explaining: call the MCP tool `sync_wiki` once. If its answer says that notes wait for an explanation, {}. Then tell the user in one line what was done, and stop. Do not write these notes yourself. If `sync_wiki` fails, say so in one line and stop.",
        at.map_or("unknown", short),
        short(head),
        stop_launch(count, legacy)
    )
}

/// What the hook at the end of an agent's turn does in the repository at
/// `root`: order a sync when the wiki is behind `HEAD`, once for each commit.
/// `seen` is the commit a hook judged last (`cl_core::hook_head`), and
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
/// a commit seen before, costs one `git` call. `legacy` names the agents of
/// the plugin of before the rename, as in [`brief`].
pub fn stop(root: &Path, count: Count, seen: Option<&str>, legacy: bool) -> Result<Stop> {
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
        reason: stop_reason(generated, &head, count, legacy),
        head,
    })
}

#[cfg(test)]
mod own_project_tests;
#[cfg(test)]
mod tests;
