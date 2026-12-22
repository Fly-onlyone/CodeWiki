//! What the app says about itself in the tray: what the backend is doing and
//! whether an agent is using it.
//!
//! The backend's answer to `GET /v1/status` is read here, and put into the
//! words of the tooltip and of the tray menu's first rows. Its count of the
//! changes to the notes also judges a note the app listed and the backend
//! did not find ([`missing`]). Everything in
//! this module is a function of its arguments, so that the words can be
//! tested without a backend or a tray.

use std::collections::{BTreeSet, HashMap};

use serde_json::Value;

/// An agent's MCP bridge that called within this many seconds is "active".
const ACTIVE_FOR: u64 = 5 * 60;

/// The longest tooltip Windows shows, in UTF-16 units: the field holds 128
/// with its end mark.
pub const TOOLTIP_UNITS: usize = 127;

/// What the backend last said it is doing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Backend {
    /// Ids of the repositories whose wiki is being updated, whoever asked.
    pub updating: Vec<String>,
    /// When an agent's MCP bridge last called.
    pub bridge: Bridge,
    /// What the backend's embedding job is doing, in a few words, while it
    /// runs.
    pub model_job: Option<String>,
    /// How many proposals wait for review in each repository, by id. `None`
    /// from a backend too old to say. On slow storage it may lack some
    /// repositories: those the backend did not count in time.
    pub proposals: Option<HashMap<String, usize>>,
    /// Which proposals wait in each repository, by their ids: the same
    /// repositories as [`Backend::proposals`]. `None` from a backend that
    /// only counts them (0.7.0 and older). The ids tell what the count
    /// cannot: a proposal that took the place of another.
    pub pending: Option<HashMap<String, BTreeSet<String>>>,
    /// A number that rises whenever a vault or a note an agent holds
    /// changes; the note list and the waiting notes are read again when it
    /// moves. An older backend does not send it.
    pub notes_rev: Option<u64>,
    /// How many calls of agents that write notes wait for their turn. 0 from
    /// a backend too old to say.
    pub waiting_calls: u64,
}

/// Whether the backend's answer to a request says that the wiki has no note
/// of the name asked for, or that the note's file is gone: both start with
/// the same words (`cl_wiki::query`).
pub fn is_no_such_note(message: &str) -> bool {
    message.contains("not found: note '")
}

/// Whether the error shown above the page is out of date: it says that a
/// note was not found and that a sync will put the wiki right, and the note
/// list that was just read again differs from the one shown, so a sync ran.
/// Any other error stays until the user acts.
pub fn answered_by_sync(error: Option<&str>, list_changed: bool) -> bool {
    list_changed && error.is_some_and(is_no_such_note)
}

/// Why a note that the app's own list offered was not found, judged once the
/// list and the status were read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The backend still lists it: its file was deleted or renamed outside
    /// CodeLore, and the next sync puts the wiki right.
    FileGone,
    /// The list was out of date and the backend had counted the change, or
    /// does not count: the click came before the poll read the list again.
    BeforeThePoll,
    /// The list was out of date and the backend's count had not moved since
    /// the list was asked for. Nothing told the app: a defect, and the one
    /// case that is reported.
    Unannounced,
}

/// Judge a note the app listed and the backend did not find. `listed` says
/// whether the list read again still has it, `list_rev` is the `notes_rev`
/// the app knew when it asked for the list it showed, and `now` the one the
/// backend answers after the new list was read.
pub fn missing(listed: bool, list_rev: Option<u64>, now: Option<u64>) -> Missing {
    match (listed, list_rev, now) {
        (true, _, _) => Missing::FileGone,
        (false, Some(shown), Some(now)) if shown == now => Missing::Unannounced,
        _ => Missing::BeforeThePoll,
    }
}

/// When an agent's MCP bridge last called the backend.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Bridge {
    /// Not asked yet, or the backend did not answer.
    #[default]
    Unknown,
    /// The backend is from before it kept track.
    OldBackend,
    /// No bridge has called this backend since it started.
    Never,
    /// A bridge last called this many seconds ago.
    Called(u64),
}

/// Read the body of `GET /v1/status`. Times are ages by the backend's own
/// clock (`now`), so that a backend on another machine with another clock
/// reads the same.
pub fn parse(body: &Value) -> Backend {
    let now = body["now"].as_u64().unwrap_or_default();
    let updating = body["updates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|update| update["repo"].as_str().map(str::to_string))
        .collect();
    let bridge = match body["bridge"]["last_call"].as_u64() {
        Some(at) => Bridge::Called(now.saturating_sub(at)),
        None => Bridge::Never,
    };
    Backend {
        updating,
        bridge,
        model_job: model_job_text(&body["model_job"]),
        proposals: body["proposals"].as_object().map(|counts| {
            counts
                .iter()
                .filter_map(|(id, count)| {
                    Some((id.clone(), usize::try_from(count.as_u64()?).ok()?))
                })
                .collect()
        }),
        pending: body["pending"].as_object().map(|repos| {
            repos
                .iter()
                .filter_map(|(id, ids)| {
                    let ids = ids.as_array()?;
                    Some((
                        id.clone(),
                        ids.iter()
                            .filter_map(|id| id.as_str().map(str::to_string))
                            .collect(),
                    ))
                })
                .collect()
        }),
        notes_rev: body["notes_rev"].as_u64(),
        waiting_calls: body["note_calls"]["waiting"].as_u64().unwrap_or_default(),
    }
}

/// The repositories whose count of waiting proposals went up from `before`
/// to `after`: each with its id, its new count and how much it rose, by id.
/// Only a repository in both counts; with no `before`, which is the first
/// answer, there is nothing to compare and so no rise.
pub fn rises(
    before: Option<&HashMap<String, usize>>,
    after: &HashMap<String, usize>,
) -> Vec<(String, usize, usize)> {
    let Some(before) = before else {
        return Vec::new();
    };
    let mut rises: Vec<(String, usize, usize)> = after
        .iter()
        .filter_map(|(id, &count)| {
            let was = *before.get(id)?;
            (count > was).then(|| (id.clone(), count, count - was))
        })
        .collect();
    rises.sort();
    rises
}

/// What the embedding job is doing, in a few words; `None` when none runs.
/// An older backend says nothing of it.
fn model_job_text(job: &Value) -> Option<String> {
    match job["phase"].as_str()? {
        "embedding" => Some(match job["repo"].as_str() {
            Some(repo) => format!("Embedding {repo} for search"),
            None => "Embedding for search".to_string(),
        }),
        _ => None,
    }
}

/// The state the tray shows: what [`state_text`] says, except that a backend
/// that would be idle but for its work on a model says that work.
pub fn state_with_job(state: String, model_job: Option<&str>) -> String {
    match model_job {
        Some(job) if state == "Idle" => job.to_string(),
        _ => state,
    }
}

/// The state the tray shows while calls of agents wait for their turn: a
/// backend that would be idle but for them says that it is busy, so that it
/// does not look broken.
pub fn state_with_calls(state: String, waiting: u64) -> String {
    match waiting {
        1 if state == "Idle" => "Busy: 1 agent call waits".to_string(),
        2.. if state == "Idle" => format!("Busy: {waiting} agent calls wait"),
        _ => state,
    }
}

/// An age in the largest unit that fits: "just now", "12 min ago", "3 h ago",
/// "2 days ago".
fn ago(seconds: u64) -> String {
    match seconds {
        0..60 => "just now".to_string(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..172_800 => format!("{} h ago", seconds / 3600),
        _ => format!("{} days ago", seconds / 86_400),
    }
}

/// What follows "MCP:" in the tooltip and the menu.
pub fn mcp_text(bridge: Bridge) -> String {
    match bridge {
        Bridge::Unknown => "unknown".to_string(),
        Bridge::OldBackend => "unknown (older backend)".to_string(),
        Bridge::Never => "no calls yet".to_string(),
        Bridge::Called(age) if age <= ACTIVE_FOR => "active".to_string(),
        Bridge::Called(age) => format!("idle (last call {})", ago(age)),
    }
}

/// What the tray says while the backend in use is busy: it runs, but does
/// not answer in time.
pub const BACKEND_BUSY: &str = "Backend busy";

/// What the app and its backend are doing, in a few words.
///
/// `busy` is what the app itself is waiting for, as its toolbar says it.
/// `updating` names the repositories whose wiki the backend is updating:
/// the open one is `current`, any other is named.
pub fn state_text(
    connected: bool,
    busy: Option<&str>,
    updating: &[String],
    current: Option<&str>,
) -> String {
    if let Some(busy) = busy {
        // The app's own update of the wiki reads as the backend's does.
        return if busy == "Syncing wiki" {
            "Updating wiki".to_string()
        } else {
            busy.to_string()
        };
    }
    if !connected {
        return "Backend not running".to_string();
    }
    match updating {
        [] => "Idle".to_string(),
        names if current.is_some_and(|current| names.iter().any(|name| name == current)) => {
            "Updating wiki".to_string()
        }
        [name] => format!("Updating wiki of {name}"),
        names => format!("Updating {} wikis", names.len()),
    }
}

/// The tooltip of the tray icon: `CodeLore - <repo> - <state> - MCP: <mcp>`,
/// at most [`TOOLTIP_UNITS`] long, with `CodeLore Dev` in a development
/// build ([`cl_core::APP_NAME`]). The repository's name comes first and is
/// what gets shortened when the whole does not fit, so that the state and
/// the MCP status stay readable.
pub fn tooltip(repo: Option<&str>, state: &str, mcp: &str) -> String {
    let app = cl_core::APP_NAME;
    let tail = format!("{state} - MCP: {mcp}");
    let whole = |repo: &str| format!("{app} - {repo} - {tail}");
    let Some(repo) = repo else {
        return cut_utf16(&format!("{app} - {tail}"), TOOLTIP_UNITS);
    };
    let full = whole(repo);
    let over = full.encode_utf16().count().saturating_sub(TOOLTIP_UNITS);
    if over == 0 {
        return full;
    }
    // One more unit goes to the "…" that marks the cut.
    let keep = repo.encode_utf16().count().saturating_sub(over + 1);
    let short = format!("{}…", cut_utf16(repo, keep));
    cut_utf16(&whole(&short), TOOLTIP_UNITS)
}

/// The start of `text` that fits in `units` UTF-16 units, never ending in
/// the middle of a character.
pub fn cut_utf16(text: &str, units: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= units
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn the_backend_status_is_read_as_ages() {
        let body = json!({
            "version": "0.2.0",
            "now": 1_763_190_000u64,
            "updates": [{ "repo": "alpha", "started": 1_763_189_990u64 }],
            "bridge": { "last_call": 1_763_189_880u64 },
            "notes_rev": 7,
            "note_calls": { "waiting": 12 },
        });
        assert_eq!(
            parse(&body),
            Backend {
                updating: names(&["alpha"]),
                bridge: Bridge::Called(120),
                model_job: None,
                proposals: None,
                pending: None,
                notes_rev: Some(7),
                waiting_calls: 12,
            }
        );
        // No bridge yet, nothing running, and a backend from before it
        // counted changes of the notes.
        let quiet = json!({ "now": 5, "updates": [], "bridge": { "last_call": null } });
        assert_eq!(
            parse(&quiet),
            Backend {
                updating: vec![],
                bridge: Bridge::Never,
                model_job: None,
                proposals: None,
                pending: None,
                notes_rev: None,
                waiting_calls: 0,
            }
        );
        // A backend that has just started counts from zero.
        assert_eq!(
            parse(&json!({ "now": 5, "notes_rev": 0 })).notes_rev,
            Some(0)
        );
        // A call the backend's clock puts in the future is "just now".
        let ahead = json!({ "now": 5, "updates": [], "bridge": { "last_call": 9 } });
        assert_eq!(parse(&ahead).bridge, Bridge::Called(0));
        // A body that is not what is expected names nothing.
        assert_eq!(
            parse(&json!("nonsense")),
            Backend {
                updating: vec![],
                bridge: Bridge::Never,
                model_job: None,
                proposals: None,
                pending: None,
                notes_rev: None,
                waiting_calls: 0,
            }
        );
    }

    #[test]
    fn a_missing_note_is_told_from_other_failures() {
        // The two answers of `read_note`, as the backend words them.
        assert!(is_no_such_note(
            "not found: note '05-Operations/CI Workflow (ci.yml).md'"
        ));
        assert!(is_no_such_note(
            "not found: note 'a.md': its file is gone from the vault. A sync will update the wiki"
        ));
        assert!(!is_no_such_note("not found: repository 'x'"));
        assert!(!is_no_such_note(
            "CodeLore's backend is not answering. The app is reconnecting; try again in a moment."
        ));
    }

    #[test]
    fn a_sync_answers_only_the_line_about_a_missing_note() {
        let gone =
            "not found: note 'a.md': its file is gone from the vault. A sync will update the wiki";
        assert!(answered_by_sync(Some(gone), true));
        // The same list: no sync ran, the line still holds.
        assert!(!answered_by_sync(Some(gone), false));
        // Another error is not about the list.
        assert!(!answered_by_sync(
            Some("Save or discard your edits first."),
            true
        ));
        assert!(!answered_by_sync(None, true));
    }

    #[test]
    fn only_a_list_nobody_said_had_changed_is_a_defect() {
        // Still listed: the file was deleted by hand, whatever the count.
        assert_eq!(missing(true, Some(4), Some(4)), Missing::FileGone);
        assert_eq!(missing(true, None, Some(9)), Missing::FileGone);
        // Gone from the list, and the backend counted a change since the
        // list was asked for: the click came before the poll.
        assert_eq!(missing(false, Some(4), Some(5)), Missing::BeforeThePoll);
        // A backend that started anew counts from zero.
        assert_eq!(missing(false, Some(4), Some(0)), Missing::BeforeThePoll);
        // Nothing to compare: a list asked for before the first status, and
        // a backend that does not count.
        assert_eq!(missing(false, None, Some(5)), Missing::BeforeThePoll);
        assert_eq!(missing(false, Some(4), None), Missing::BeforeThePoll);
        // Gone from the list while the count stood still.
        assert_eq!(missing(false, Some(4), Some(4)), Missing::Unannounced);
        assert_eq!(missing(false, Some(0), Some(0)), Missing::Unannounced);
    }

    fn counts(pairs: &[(&str, usize)]) -> HashMap<String, usize> {
        pairs.iter().map(|(id, n)| (id.to_string(), *n)).collect()
    }

    #[test]
    fn the_waiting_proposals_are_counted_per_repository() {
        let body = json!({ "now": 5, "proposals": { "alpha": 2, "beta": 0 } });
        assert_eq!(
            parse(&body).proposals,
            Some(counts(&[("alpha", 2), ("beta", 0)]))
        );
        assert_eq!(
            parse(&json!({ "now": 5, "proposals": {} })).proposals,
            Some(HashMap::new())
        );
        // A count that is not a number is left out.
        assert_eq!(
            parse(&json!({ "proposals": { "alpha": "many", "beta": 1 } })).proposals,
            Some(counts(&[("beta", 1)]))
        );
        // An older backend says nothing of proposals.
        assert_eq!(parse(&json!({ "now": 5 })).proposals, None);
    }

    #[test]
    fn the_waiting_proposals_are_named_per_repository() {
        let body = json!({
            "now": 5,
            "proposals": { "alpha": 2, "beta": 0 },
            "pending": { "alpha": ["note-b", "note-a"], "beta": [] },
        });
        let pending = parse(&body).pending.unwrap();
        assert_eq!(
            pending["alpha"],
            BTreeSet::from(["note-a".to_string(), "note-b".to_string()])
        );
        assert!(pending["beta"].is_empty());
        assert_eq!(pending.len(), 2);
        // What is no list is left out, and what is no id within a list.
        let odd = json!({ "pending": { "alpha": 3, "beta": ["x", 7] } });
        let pending = parse(&odd).pending.unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending["beta"], BTreeSet::from(["x".to_string()]));
        // A backend that only counts them names none.
        assert_eq!(
            parse(&json!({ "now": 5, "proposals": { "alpha": 2 } })).pending,
            None
        );
    }

    #[test]
    fn a_rise_is_a_count_that_went_up_in_a_repository_known_before() {
        let before = counts(&[("alpha", 2), ("beta", 1), ("gamma", 4)]);
        let after = counts(&[("alpha", 3), ("beta", 1), ("gamma", 1), ("delta", 5)]);
        assert_eq!(
            rises(Some(&before), &after),
            vec![("alpha".to_string(), 3, 1)]
        );
        // From none to some is a rise too.
        assert_eq!(
            rises(
                Some(&counts(&[("a", 0), ("b", 1)])),
                &counts(&[("a", 2), ("b", 3)])
            ),
            vec![("a".to_string(), 2, 2), ("b".to_string(), 3, 2)]
        );
        // The first answer is the baseline.
        assert!(rises(None, &after).is_empty());
        assert!(rises(Some(&after), &after).is_empty());
    }

    #[test]
    fn work_on_a_model_is_said_when_nothing_else_is_going_on() {
        let job = |job: Value| parse(&json!({ "now": 5, "model_job": job })).model_job;
        assert_eq!(
            job(json!({ "phase": "embedding", "repo": "alpha" })).as_deref(),
            Some("Embedding alpha for search")
        );
        assert_eq!(
            job(json!({ "phase": "embedding" })).as_deref(),
            Some("Embedding for search")
        );
        // A phase that is over, or one an older backend had, says nothing; no
        // text mentions a game.
        for phase in ["done", "failed", "cancelled", "paused", "downloading"] {
            assert_eq!(job(json!({ "phase": phase, "repo": "alpha" })), None);
        }
        // No job, and a backend from before it had any.
        assert_eq!(job(Value::Null), None);
        assert_eq!(parse(&json!({ "now": 5 })).model_job, None);

        // An idle backend says the job; anything else comes first.
        let embedding = Some("Embedding alpha for search");
        assert_eq!(
            state_with_job("Idle".into(), embedding),
            "Embedding alpha for search"
        );
        assert_eq!(
            state_with_job("Updating wiki".into(), embedding),
            "Updating wiki"
        );
        assert_eq!(state_with_job("Idle".into(), None), "Idle");
    }

    #[test]
    fn a_bridge_is_active_for_five_minutes_after_a_call() {
        assert_eq!(mcp_text(Bridge::Called(0)), "active");
        assert_eq!(mcp_text(Bridge::Called(300)), "active");
        assert_eq!(mcp_text(Bridge::Called(301)), "idle (last call 5 min ago)");
        assert_eq!(
            mcp_text(Bridge::Called(12 * 60 + 59)),
            "idle (last call 12 min ago)"
        );
        assert_eq!(
            mcp_text(Bridge::Called(3 * 3600 + 5)),
            "idle (last call 3 h ago)"
        );
        assert_eq!(
            mcp_text(Bridge::Called(47 * 3600)),
            "idle (last call 47 h ago)"
        );
        assert_eq!(
            mcp_text(Bridge::Called(3 * 86_400)),
            "idle (last call 3 days ago)"
        );
        assert_eq!(mcp_text(Bridge::Never), "no calls yet");
        assert_eq!(mcp_text(Bridge::OldBackend), "unknown (older backend)");
        assert_eq!(mcp_text(Bridge::Unknown), "unknown");
    }

    #[test]
    fn the_state_names_what_is_running() {
        assert_eq!(state_text(true, None, &[], Some("alpha")), "Idle");
        assert_eq!(state_text(true, None, &[], None), "Idle");
        // An update of the open repository, whoever started it.
        assert_eq!(
            state_text(true, None, &names(&["alpha"]), Some("alpha")),
            "Updating wiki"
        );
        assert_eq!(
            state_text(true, Some("Syncing wiki"), &[], Some("alpha")),
            "Updating wiki"
        );
        // An update of another repository is named.
        assert_eq!(
            state_text(true, None, &names(&["beta"]), Some("alpha")),
            "Updating wiki of beta"
        );
        assert_eq!(
            state_text(true, None, &names(&["beta", "gamma"]), Some("alpha")),
            "Updating 2 wikis"
        );
        assert_eq!(
            state_text(true, None, &names(&["beta", "alpha"]), Some("alpha")),
            "Updating wiki"
        );
        // What the app itself waits for comes first.
        assert_eq!(
            state_text(false, Some("Connecting"), &[], None),
            "Connecting"
        );
        assert_eq!(state_text(false, None, &[], None), "Backend not running");
    }

    #[test]
    fn the_tooltip_names_repository_state_and_mcp() {
        let app = cl_core::APP_NAME;
        assert_eq!(
            tooltip(Some("CodeLore"), "Updating wiki", "active"),
            format!("{app} - CodeLore - Updating wiki - MCP: active")
        );
        assert_eq!(
            tooltip(None, "Idle", "no calls yet"),
            format!("{app} - Idle - MCP: no calls yet")
        );
    }

    #[test]
    fn a_long_repository_name_is_what_the_tooltip_shortens() {
        let long = "r".repeat(200);
        let tip = tooltip(Some(&long), "Updating wiki", "idle (last call 12 min ago)");
        assert_eq!(tip.encode_utf16().count(), TOOLTIP_UNITS);
        let app = cl_core::APP_NAME;
        assert!(tip.starts_with(&format!("{app} - rrrr")));
        assert!(tip.ends_with("… - Updating wiki - MCP: idle (last call 12 min ago)"));
        // One unit over is enough to shorten.
        let state = "Idle";
        let fits = TOOLTIP_UNITS - format!("{app} -  - Idle - MCP: active").len();
        let exact = "x".repeat(fits);
        assert_eq!(
            tooltip(Some(&exact), state, "active")
                .encode_utf16()
                .count(),
            TOOLTIP_UNITS
        );
        assert!(!tooltip(Some(&exact), state, "active").contains('…'));
        let over = "x".repeat(fits + 1);
        let tip = tooltip(Some(&over), state, "active");
        assert_eq!(tip.encode_utf16().count(), TOOLTIP_UNITS);
        assert!(tip.contains("x… - Idle"));
    }

    #[test]
    fn a_cut_never_splits_a_character() {
        assert_eq!(cut_utf16("abc", 2), "ab");
        assert_eq!(cut_utf16("abc", 3), "abc");
        assert_eq!(cut_utf16("abc", 9), "abc");
        assert_eq!(cut_utf16("abc", 0), "");
        // "𝄞" takes two UTF-16 units: it goes whole or not at all.
        assert_eq!(cut_utf16("a𝄞b", 2), "a");
        assert_eq!(cut_utf16("a𝄞b", 3), "a𝄞");
        // A name of such characters still gives a tooltip that fits.
        let clefs = "𝄞".repeat(100);
        let tip = tooltip(Some(&clefs), "Idle", "active");
        assert!(tip.encode_utf16().count() <= TOOLTIP_UNITS);
        assert!(tip.ends_with("… - Idle - MCP: active"));
    }

    #[test]
    fn waiting_agent_calls_show_only_when_nothing_else_does() {
        let with = |state: &str, waiting| state_with_calls(state.to_string(), waiting);
        assert_eq!(with("Idle", 0), "Idle");
        assert_eq!(with("Idle", 1), "Busy: 1 agent call waits");
        assert_eq!(with("Idle", 56), "Busy: 56 agent calls wait");
        assert_eq!(with("Updating wiki", 56), "Updating wiki");
    }
}
