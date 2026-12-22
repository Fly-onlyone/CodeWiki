//! `codelore hook tool-use`: what an agent is told before a tool call.

use std::path::PathBuf;

use super::{HookAgent, HookPlace, hook_input_up_to};

/// Before a tool call of an agent in the session that started in `repo`. Two
/// things, each for each agent of the session (`cl_core::hook_briefed`):
///
/// 1. Claude Code only: when the call works in another project that has a
///    wiki, tell the agent what CodeLore knows of it ([`other_project_hook`]).
/// 2. Both hosts, in the session's own project when it has a wiki and the
///    owner's switch is on (`cl_core::agent_facts`): at the agent's first edit
///    of a file, a card of what the wiki's note says about it, and at its first
///    search a reminder of the search tools ([`own_project_hook`]).
///
/// Everything that is not a plain yes is silence: input that is no JSON object,
/// a call with no session, a folder kept from coding agents, a switch that is
/// off, a state that cannot be kept (or every call would say it again), and
/// any error. It never refuses a call and never opens the index. The cheapest
/// checks come first: a call that neither edits nor searches, on a host with
/// no other-project briefing, ends before any file is read.
pub(super) fn tool_use_hook(repo: &std::path::Path, agent: HookAgent) {
    let started = std::time::Instant::now();
    let host = host_of(agent);
    // Without the host's project folder Claude Code's own project cannot be
    // told from another. Codex names none: its session works in the folder
    // its input names as `cwd`.
    if host == cl_wiki::briefing::Host::ClaudeCode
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
    if host == cl_wiki::briefing::Host::Codex && call == OwnCall::Other {
        return;
    }
    let cwd = match host {
        cl_wiki::briefing::Host::Codex => input["cwd"].as_str(),
        cl_wiki::briefing::Host::ClaudeCode => None,
    };
    // This also says nothing when the session's own folder is kept.
    let Some(own) = HookPlace::at(repo, cwd) else {
        return;
    };
    if host == cl_wiki::briefing::Host::ClaudeCode
        && let Some(place) = cl_wiki::briefing::tool_place(&input)
        && let Some(root) = cl_wiki::briefing::other_project(&place, &own.root)
    {
        other_project_hook(&own, &input, session, &root);
        return;
    }
    if call != OwnCall::Other {
        own_project_hook(&own, host, &input, session, call, started);
    }
}

fn host_of(agent: HookAgent) -> cl_wiki::briefing::Host {
    match agent {
        HookAgent::ClaudeCode => cl_wiki::briefing::Host::ClaudeCode,
        HookAgent::Codex => cl_wiki::briefing::Host::Codex,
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
/// CodeLore knows of it. Silent for a folder kept from coding agents, a state
/// that cannot be kept, a root another hook of the same moment kept first, a
/// linked worktree, and any error. No git call is made before the last two
/// checks.
fn other_project_hook(
    own: &HookPlace,
    input: &serde_json::Value,
    session: &str,
    root: &std::path::Path,
) {
    if cl_core::agents_off::blocking(&own.entries, root).is_some() {
        return;
    }
    use cl_core::hook_briefed::{agent_key, mark, seen};
    let agent = agent_key(input["agent_id"].as_str());
    if seen(&own.data, session, agent, root) {
        return;
    }
    // Kept before the git calls and before the briefing, which may be slow:
    // a call that is judged silent, or a briefing that takes long, must not be
    // paid for again at every tool call.
    if !matches!(mark(&own.data, session, agent, root), Ok(true))
        || cl_wiki::git::is_linked_worktree(root)
    {
        return;
    }
    // A session in a linked worktree that touches the main checkout it was
    // made from works in the same repository.
    let key = cl_core::hook_briefed::folder_key;
    let of_this_repository = [&own.start, &own.root].into_iter().any(|folder| {
        cl_wiki::git::main_checkout(folder).is_some_and(|main| key(&main) == key(root))
    });
    if of_this_repository {
        return;
    }
    let Ok(Some(text)) = cl_wiki::briefing::other_project_briefing(&own.root, root) else {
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
    /// It searches (`cl_wiki::briefing::is_search`).
    Search,
    /// Anything else.
    Other,
}

impl OwnCall {
    fn of(host: cl_wiki::briefing::Host, input: &serde_json::Value) -> Self {
        let paths = cl_wiki::briefing::edit_paths(host, input);
        if !paths.is_empty() {
            Self::Edit(paths)
        } else if cl_wiki::briefing::is_search(input) {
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
    parts: Vec<(cl_core::hook_log::Kind, usize, cl_core::hook_log::Part)>,
}

/// A call that edits or searches in the session's own project, which has a
/// wiki, with the switch of `cl_core::agent_facts` read first and the
/// session's state read once: an edit of a file gets the card of its note
/// (once for each file and agent, three cards at most in one call, then one
/// line each once the agent has had fifteen), and the first search of an
/// agent gets the reminder of the search tools (once for each agent). A
/// project with no wiki gets nothing, and nothing is kept for it.
fn own_project_hook(
    own: &HookPlace,
    host: cl_wiki::briefing::Host,
    input: &serde_json::Value,
    session: &str,
    call: OwnCall,
    started: std::time::Instant,
) {
    if !own.wiki || !cl_core::agent_facts::allowed(&own.data) {
        return;
    }
    let agent = cl_core::hook_briefed::agent_key(input["agent_id"].as_str());
    let kept = cl_core::hook_briefed::kept(&own.data, session, agent);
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
        .map(|&(kind, chars, part)| cl_core::hook_log::Entry {
            host: host.name(),
            kind,
            chars,
            millis,
            part,
        })
        .collect();
    let _ = cl_core::hook_log::record(&own.data, &entries);
}

/// The reminder of the search tools, when `agent` was not given it yet and the
/// search works in the session's own project. It is kept before it is said,
/// so a state that cannot be kept says nothing.
fn search_facts(
    own: &HookPlace,
    host: cl_wiki::briefing::Host,
    input: &serde_json::Value,
    session: &str,
    agent: &str,
    kept: &cl_core::hook_briefed::Kept,
) -> Option<Facts> {
    use cl_core::hook_briefed::{SEARCH, update, within};
    if kept.search_seen() {
        return None;
    }
    // Where the search looks: the folder it names, else where it runs.
    let place = cl_wiki::briefing::tool_place(input)?;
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
    let text = cl_wiki::briefing::search_reminder(host, cl_core::env::legacy_launch());
    let parts = vec![(
        cl_core::hook_log::Kind::Reminder,
        text.chars().count(),
        cl_core::hook_log::Part::Skipped,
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
    found: Option<cl_wiki::briefing::FileNote>,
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
    kept: &cl_core::hook_briefed::Kept,
    paths: &[String],
) -> Option<Facts> {
    use cl_core::hook_briefed::{CARD, LINE, NONE, update, value, within};
    use cl_wiki::briefing::{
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
        if cl_core::agents_off::blocking(&own.entries, &root).is_some() {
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
    use cl_core::hook_log::{Kind, Part};
    let (importers, asked) = if cards.is_empty() || backend_skipped(own, &cards) {
        (vec![None; cards.len()], false)
    } else {
        let items = cards
            .iter()
            .map(|e| (e.root.clone(), e.rel.clone()))
            .collect();
        (importers_from_backend(items, backend_budget()), true)
    };
    let mut texts = Vec::new();
    let mut parts = Vec::new();
    for (edited, importers) in cards.iter().zip(&importers) {
        let Some(found) = &edited.found else {
            continue;
        };
        let text = cl_wiki::briefing::card_text(&cl_wiki::briefing::Card {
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
        let text = cl_wiki::briefing::line_text(&edited.rel, &found.note, &found.text);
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
/// The last is told from `CODELORE_URL` and the app's settings, with no
/// network call; a backend named by a loopback address is this machine's.
fn backend_skipped(own: &HookPlace, cards: &[&Edited]) -> bool {
    own.in_worktree()
        || cards.iter().any(|e| {
            e.root != own.root && e.root != own.start && cl_wiki::git::is_linked_worktree(&e.root)
        })
        || cl_client::named_url().is_some_and(|url| !cl_client::is_loopback_url(&url))
}

/// The suffix of the variable that sets, in milliseconds, how long the hook
/// waits for the backend's part of a card: `CODELORE_HOOK_BACKEND_MS`.
const BACKEND_BUDGET_VAR: &str = "HOOK_BACKEND_MS";

/// How long the hook waits in all for the backend's part of a card:
/// `cl_wiki::briefing::BACKEND_BUDGET`, or the milliseconds that
/// [`BACKEND_BUDGET_VAR`] names. A busy machine can miss the default, and the
/// card then comes without the importers; the tests that check the importers
/// set a longer wait so that they do not depend on the machine's load.
fn backend_budget() -> std::time::Duration {
    backend_budget_in(|name| std::env::var(name).ok())
}

/// [`backend_budget`], with the environment read through `env`: the
/// variable's `CODELORE_` name, else its legacy `CODEWIKI_` one.
fn backend_budget_in(env: impl Fn(&str) -> Option<String>) -> std::time::Duration {
    cl_core::env::var_with(BACKEND_BUDGET_VAR, env)
        .and_then(|ms| ms.trim().parse().ok())
        .map_or(
            cl_wiki::briefing::BACKEND_BUDGET,
            std::time::Duration::from_millis,
        )
}

/// Who imports each file `items` (the project's folder and the path below it),
/// from the backend that already runs, within `budget` in all. Finds a backend
/// and never starts one. A file whose answer did not arrive in time, or at all,
/// has `None`.
fn importers_from_backend(
    items: Vec<(PathBuf, String)>,
    budget: std::time::Duration,
) -> Vec<Option<cl_wiki::briefing::Importers>> {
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
    tx: &std::sync::mpsc::Sender<(usize, Option<cl_wiki::briefing::Importers>)>,
) {
    let Ok(Some(backend)) = cl_client::Backend::find() else {
        return;
    };
    let Ok(listing) = backend.get("/v1/repos") else {
        return;
    };
    for (at, (root, rel)) in items.iter().enumerate() {
        let Some(id) = listed_id(&listing, root) else {
            continue;
        };
        let route = format!("/v1/repos/{id}/context?target={}", cl_client::encode(rel));
        if let Ok(context) = backend.get(&route) {
            let _ = tx.send((at, cl_wiki::briefing::importers_of(&context)));
        }
    }
}

/// The id of the project at `root` in the backend's `GET /v1/repos` answer.
/// Nothing is added to the list.
fn listed_id(listing: &serde_json::Value, root: &std::path::Path) -> Option<String> {
    use cl_core::hook_briefed::folder_key;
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

#[cfg(test)]
mod tests {
    use super::backend_budget_in;
    use std::time::Duration;

    #[test]
    fn the_backend_wait_is_read_under_the_new_name_then_the_legacy_one() {
        let env = |vars: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                vars.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| value.to_string())
            }
        };
        assert_eq!(
            backend_budget_in(env(&[("CODEWIKI_HOOK_BACKEND_MS", "1234")])),
            Duration::from_millis(1234)
        );
        assert_eq!(
            backend_budget_in(env(&[
                ("CODELORE_HOOK_BACKEND_MS", "5"),
                ("CODEWIKI_HOOK_BACKEND_MS", "1234")
            ])),
            Duration::from_millis(5)
        );
        assert_eq!(
            backend_budget_in(env(&[("CODELORE_HOOK_BACKEND_MS", "")])),
            cl_wiki::briefing::BACKEND_BUDGET
        );
    }
}
