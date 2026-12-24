//! The review queue as the app keeps it: the pending proposals, which of them
//! are selected, which opens after a decision, and what the user is told.
//! No UI here; `review_view.rs` draws the page and runs the requests.
//!
//! A sync proposes a change to a note someone edited by hand, and a coding
//! agent proposes its explanation of such a note. Each waits for a decision,
//! one at a time or several at once.

use std::collections::{BTreeSet, HashMap};

use cl_client::DecideResult;
use cl_core::proposal_review::Mode;
use serde_json::Value;

use crate::doc::Action;
use crate::mui::checkbox::Check;
use crate::mui::feedback::Tone;
use crate::toasts::{Notice, Topic};

/// What made a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A sync: the code under the note changed.
    Sync,
    /// A coding agent that explained the note.
    Agent,
    /// A sync that found notes written by hand about code that is gone: one
    /// proposal to delete them all, with any of them left out.
    Retire,
}

impl Kind {
    /// The word on the proposal's chip.
    pub fn label(self) -> &'static str {
        match self {
            Self::Sync => "Sync",
            Self::Agent => "Agent",
            Self::Retire => "Retire",
        }
    }
}

/// What the queue calls a retire proposal, which is about no single note.
pub const RETIRE_NAME: &str = "Notes about code that is gone";

/// Why a reviewer agent left a proposal for the person: `held` in the
/// proposal's JSON. A proposal that nobody held has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// Who held it, as the backend names the reviewer.
    pub by: String,
    pub reason: String,
}

impl Held {
    /// What the held proposal says above its text.
    pub fn text(&self) -> String {
        format!("{} held this for you: {}", self.by, self.reason)
    }
}

/// The `held` of a proposal's JSON. A proposal without it, and so one from a
/// backend that knows no review modes, has none. A held without `by` is the
/// reviewer's, and one without a reason says so.
pub fn held_in(proposal: &Value) -> Option<Held> {
    let held = proposal.get("held").filter(|held| held.is_object())?;
    let word = |key: &str, otherwise: &str| {
        held[key]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .unwrap_or(otherwise)
            .to_string()
    };
    Some(Held {
        by: word("by", "The reviewer"),
        reason: word("reason", "no reason was given"),
    })
}

/// One pending proposal, as the queue lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    /// Vault-relative path of the note.
    pub note_path: String,
    pub kind: Kind,
    pub reason: String,
    /// Set while a reviewer agent holds the proposal for the person.
    pub held: Option<Held>,
}

impl Item {
    /// The note's name: its file name without `.md`. A retire proposal has
    /// a name of its own.
    pub fn name(&self) -> &str {
        match self.kind {
            Kind::Retire => RETIRE_NAME,
            _ => note_name(&self.note_path),
        }
    }
}

/// The notes a retire proposal would delete, by vault path, from what
/// `GET /v1/repos/{id}/proposals/{pid}` answered; none for any other
/// proposal.
pub fn retire_notes(detail: &Value) -> Vec<String> {
    detail["proposal"]["retire"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|note| note["path"].as_str())
        .map(str::to_string)
        .collect()
}

/// The label of the button that deletes the notes of a retire proposal of
/// `notes` notes, `kept` of which the user left out. `None` when that leaves
/// none to delete: only the button that keeps them all has a use then.
pub fn retire_label(notes: usize, kept: usize) -> Option<String> {
    let deleted = notes.saturating_sub(kept);
    Some(match (deleted, kept) {
        (0, _) => return None,
        (1, 0) => "Delete 1 note".to_string(),
        (n, 0) => format!("Delete {n} notes"),
        (1, k) => format!("Delete 1 note, keep {k}"),
        (n, k) => format!("Delete {n} notes, keep {k}"),
    })
}

/// The name of the note at `path`, as the queue and the toasts say it.
pub fn note_name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".md").unwrap_or(file)
}

/// The pending proposals in what `GET /v1/repos/{id}/proposals` answered,
/// in its order. A proposal with no kind is a sync's, as on the backend.
pub fn pending(proposals: &Value) -> Vec<Item> {
    proposals
        .as_array()
        .into_iter()
        .flatten()
        .filter(|proposal| proposal["status"] == "pending")
        .filter_map(|proposal| {
            Some(Item {
                id: proposal["id"].as_str()?.to_string(),
                note_path: proposal["note_path"].as_str()?.to_string(),
                kind: match proposal["kind"].as_str() {
                    Some("agent") => Kind::Agent,
                    Some("retire") => Kind::Retire,
                    _ => Kind::Sync,
                },
                reason: proposal["reason"].as_str().unwrap_or("").to_string(),
                held: held_in(proposal),
            })
        })
        .collect()
}

/// How a row of the queue was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// The row alone.
    Plain,
    /// With Ctrl: the row joins the selection or leaves it.
    Toggle,
    /// With Shift: the rows from the last one clicked to this one.
    Range,
}

impl Click {
    /// The click the keys held make. Shift wins over Ctrl.
    pub fn with_keys(control: bool, shift: bool) -> Self {
        match (control, shift) {
            (_, true) => Self::Range,
            (true, false) => Self::Toggle,
            (false, false) => Self::Plain,
        }
    }
}

/// Which proposals of the queue are selected, by id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    ids: BTreeSet<String>,
    /// The row a range starts from: the last one clicked.
    anchor: Option<String>,
}

impl Selection {
    /// Change the selection as a click on the row `id` of the queue `order`
    /// does. Returns the proposal to open: a plain click opens its row.
    pub fn click(&mut self, order: &[String], id: &str, how: Click) -> Option<String> {
        let row = order.iter().position(|known| known == id)?;
        match how {
            Click::Plain => {
                self.ids = BTreeSet::from([id.to_string()]);
                self.anchor = Some(id.to_string());
                return Some(id.to_string());
            }
            Click::Toggle => self.toggle(id),
            Click::Range => {
                let from = self
                    .anchor
                    .as_ref()
                    .and_then(|anchor| order.iter().position(|known| known == anchor));
                match from {
                    Some(from) => {
                        let (low, high) = (from.min(row), from.max(row));
                        self.ids = order[low..=high].iter().cloned().collect();
                    }
                    None => {
                        self.ids = BTreeSet::from([id.to_string()]);
                        self.anchor = Some(id.to_string());
                    }
                }
            }
        }
        None
    }

    /// Add `id` to the selection, or take it out: its checkbox, or a click
    /// with Ctrl.
    pub fn toggle(&mut self, id: &str) {
        if !self.ids.remove(id) {
            self.ids.insert(id.to_string());
        }
        self.anchor = Some(id.to_string());
    }

    pub fn select_all(&mut self, order: &[String]) {
        self.ids = order.iter().cloned().collect();
    }

    pub fn clear(&mut self) {
        self.ids.clear();
        self.anchor = None;
    }

    /// The checkbox above the queue: everything selected clears the
    /// selection, anything else selects every row.
    pub fn toggle_all(&mut self, order: &[String]) {
        if self.header(order) == Check::Checked {
            self.clear();
        } else {
            self.select_all(order);
        }
    }

    /// Drop the ids that are no longer pending.
    pub fn retain(&mut self, pending: &[String]) {
        self.ids.retain(|id| pending.contains(id));
        if self
            .anchor
            .as_ref()
            .is_some_and(|anchor| !pending.contains(anchor))
        {
            self.anchor = None;
        }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// The selected ids, in the order of the queue.
    pub fn in_order(&self, order: &[String]) -> Vec<String> {
        order
            .iter()
            .filter(|id| self.ids.contains(*id))
            .cloned()
            .collect()
    }

    /// What the checkbox above the queue shows: every row selected, none, or
    /// some.
    pub fn header(&self, order: &[String]) -> Check {
        let selected = order.iter().filter(|id| self.ids.contains(*id)).count();
        match selected {
            0 => Check::Unchecked,
            n if n == order.len() => Check::Checked,
            _ => Check::Indeterminate,
        }
    }
}

/// The proposal to open after a decision on `decided`: the first one after
/// `current` in `order` that was not decided, else the nearest one before
/// it, else none. With no `current`, or one not in `order`, the first that
/// was not decided.
pub fn next_after(order: &[String], decided: &[String], current: Option<&str>) -> Option<String> {
    let left = |id: &&String| !decided.contains(*id);
    let at = current.and_then(|current| order.iter().position(|id| id == current));
    let Some(at) = at else {
        return order.iter().find(left).cloned();
    };
    order[at + 1..]
        .iter()
        .find(left)
        .or_else(|| order[..at].iter().rev().find(left))
        .cloned()
}

/// The proposal to show once the queue has been loaded again after a
/// decision. `order` is the queue before, `pending` after. The open one
/// stays when it was not decided and still waits; otherwise the next one
/// ([`next_after`]), and the first of the queue when that finds none. `None`
/// only when nothing waits.
pub fn after_decision(
    order: &[String],
    pending: &[String],
    decided: &[String],
    current: Option<&str>,
) -> Option<String> {
    if let Some(current) = current
        && pending.iter().any(|id| id == current)
        && !decided.iter().any(|id| id == current)
    {
        return Some(current.to_string());
    }
    // What another client decided meanwhile is gone as well.
    let gone: Vec<String> = order
        .iter()
        .filter(|id| decided.contains(*id) || !pending.contains(*id))
        .cloned()
        .collect();
    next_after(order, &gone, current).or_else(|| pending.first().cloned())
}

/// The warning shown while the selection holds a sync's and an agent's
/// proposal for the same note: approving both writes one, and the other no
/// longer fits the note. `None` when there is no such pair.
pub fn clash_warning(items: &[Item], selection: &Selection) -> Option<String> {
    // Each note with a selected proposal, and which kinds are selected.
    let mut notes: Vec<(&str, &str, [bool; 2])> = Vec::new();
    for item in items.iter().filter(|item| selection.contains(&item.id)) {
        let slot = match notes
            .iter()
            .position(|(path, _, _)| *path == item.note_path)
        {
            Some(slot) => slot,
            None => {
                notes.push((&item.note_path, item.name(), [false; 2]));
                notes.len() - 1
            }
        };
        notes[slot].2[usize::from(item.kind == Kind::Agent)] = true;
    }
    let names: Vec<&str> = notes
        .iter()
        .filter(|(_, _, [sync, agent])| *sync && *agent)
        .map(|(_, name, _)| *name)
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "{}: a sync and an agent proposal are both selected. Only one of them can be written, and the other will be superseded.",
            names.join(", ")
        )
    })
}

/// The lines of the details pane beside the queue.
pub fn counts(items: &[Item], selected: usize) -> Vec<String> {
    if items.is_empty() {
        return vec!["Nothing waits".to_string()];
    }
    let of = |kind: Kind| items.iter().filter(|item| item.kind == kind).count();
    let (syncs, agents, retires) = (of(Kind::Sync), of(Kind::Agent), of(Kind::Retire));
    let mut lines = vec![format!("{} waiting", items.len())];
    if syncs > 0 {
        lines.push(format!("{syncs} from a sync"));
    }
    if agents > 0 {
        lines.push(format!("{agents} from a coding agent"));
    }
    if retires > 0 {
        lines.push(format!("{retires} about notes of code that is gone"));
    }
    if selected > 0 {
        lines.push(format!("{selected} selected"));
    }
    lines
}

/// What the user is told after a decision: what went through, and a warning
/// that lists what did not. `items` is the queue before the decision, for
/// the names of the notes.
pub fn decided_notices(approve: bool, results: &[DecideResult], items: &[Item]) -> Vec<Notice> {
    // The note a proposal was for: as the backend names it, else as the
    // queue did, else the proposal's id.
    let path = |result: &DecideResult| -> Option<String> {
        result.note_path.clone().or_else(|| {
            let item = items.iter().find(|item| item.id == result.id)?;
            Some(item.note_path.clone())
        })
    };
    let name = |result: &DecideResult| -> String {
        path(result).map_or_else(|| result.id.clone(), |path| note_name(&path).to_string())
    };
    let notice = |key: &str, tone, title: String| Notice {
        key: key.into(),
        tone,
        topic: Topic::Review,
        title,
        body: None,
        action: None,
        throttle: false,
    };
    // A retire proposal writes no note: it deletes notes, or keeps them.
    let retires = |result: &DecideResult| {
        items
            .iter()
            .any(|item| item.id == result.id && item.kind == Kind::Retire)
    };
    let (done, failed): (Vec<&DecideResult>, Vec<&DecideResult>) =
        results.iter().partition(|result| result.ok);
    let mut notices = Vec::new();
    let title = match (done.as_slice(), approve) {
        ([], _) => None,
        ([one], true) if retires(one) && one.error.is_some() => {
            Some("Some notes about code that is gone stay".into())
        }
        ([one], true) if retires(one) => Some("Retired the notes about code that is gone".into()),
        ([one], false) if retires(one) => Some("Kept the notes as history".into()),
        ([one], true) => Some(format!("Written to {}", name(one))),
        ([one], false) => Some(format!("Rejected the proposal for {}", name(one))),
        (several, true) => Some(format!("Approved {}", several.len())),
        (several, false) => Some(format!("Rejected {}", several.len())),
    };
    if let Some(title) = title {
        // One note written: the way to it.
        let open = match done.as_slice() {
            [one] if approve && !retires(one) => {
                path(one).map(|path| ("Open note".to_string(), Action::Note(path)))
            }
            _ => None,
        };
        let stayed = match done.as_slice() {
            [one] => one.error.as_deref().filter(|_| retires(one)),
            _ => None,
        };
        let tone = match stayed {
            Some(_) => Tone::Warning,
            None => Tone::Success,
        };
        notices.push(Notice {
            action: open,
            body: stayed.map(|notes| {
                format!("They changed since the proposal, or git cannot bring them back: {notes}.")
            }),
            ..notice(DECIDED_KEY, tone, title)
        });
    }
    if !failed.is_empty() {
        let verb = if approve { "approved" } else { "rejected" };
        let title = match failed.len() {
            1 => format!("1 proposal was not {verb}"),
            n => format!("{n} proposals were not {verb}"),
        };
        let lines: Vec<String> = failed
            .iter()
            .map(|result| {
                let why = result
                    .error
                    .as_deref()
                    .unwrap_or("the backend did not say why");
                format!("{}: {why}", name(result))
            })
            .collect();
        notices.push(Notice {
            body: Some(lines.join("\n")),
            ..notice(FAILED_KEY, Tone::Warning, title)
        });
    }
    notices
}

/// The key of the notice of what a decision did, and of the one that lists
/// what it could not do; each replaces the last of its kind.
const DECIDED_KEY: &str = "review-decided";
const FAILED_KEY: &str = "review-failed";

/// The key of the notice that new proposals wait in the repository `id`.
pub fn rise_key(id: &str) -> String {
    format!("review:{id}")
}

/// The notice that new proposals wait in the repository `id`, named `name`.
pub fn rise_notice(id: &str, name: &str, increase: usize) -> Notice {
    let title = match increase {
        1 => format!("1 new review in {name}"),
        n => format!("{n} new reviews in {name}"),
    };
    Notice {
        key: rise_key(id),
        tone: Tone::Info,
        topic: Topic::Review,
        title,
        body: None,
        action: Some(("Open review".into(), Action::OpenReview(id.to_string()))),
        // The status poll may tell it again every few seconds.
        throttle: true,
    }
}

/// What the buttons above the open proposal decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Targets {
    /// Nothing that waits is open or selected.
    Nothing,
    /// The proposal on the page, alone.
    Open(String),
    /// The selected proposals, in the queue's order.
    Selected(Vec<String>),
}

impl Targets {
    /// The ids to decide.
    pub fn ids(&self) -> Vec<String> {
        match self {
            Self::Nothing => Vec::new(),
            Self::Open(id) => vec![id.clone()],
            Self::Selected(ids) => ids.clone(),
        }
    }

    /// The labels of the approve and the reject button; `None` when there
    /// is nothing to decide.
    pub fn labels(&self) -> Option<(String, String)> {
        match self {
            Self::Nothing => None,
            Self::Open(_) => Some(("Approve and write".into(), "Reject".into())),
            Self::Selected(ids) => Some((
                format!("Approve {}", ids.len()),
                format!("Reject {}", ids.len()),
            )),
        }
    }
}

/// What a decision acts on: the selection whenever it holds anything, the
/// open proposal only while nothing is selected. A selection of the open
/// proposal alone is that proposal, and so is a selection of the one whose
/// detail is `loading`, which a plain click on its row is about to open.
/// Only what waits in `order` counts.
pub fn targets(
    order: &[String],
    selection: &Selection,
    open: Option<&str>,
    loading: Option<&str>,
) -> Targets {
    let waits = |id: &&str| order.iter().any(|known| known == id);
    let open = open.filter(waits);
    match (selection.in_order(order).as_slice(), open) {
        ([], Some(open)) => Targets::Open(open.to_string()),
        ([], None) => Targets::Nothing,
        ([one], _) if Some(one.as_str()) == open || Some(one.as_str()) == loading => {
            Targets::Open(one.clone())
        }
        (selected, _) => Targets::Selected(selected.to_vec()),
    }
}

/// The notes an approval wrote, by vault path: none for a rejection.
pub fn written(approve: bool, results: &[DecideResult], items: &[Item]) -> Vec<String> {
    if !approve {
        return Vec::new();
    }
    results
        .iter()
        .filter(|result| result.ok)
        .filter_map(|result| {
            result.note_path.clone().or_else(|| {
                let item = items.iter().find(|item| item.id == result.id)?;
                Some(item.note_path.clone())
            })
        })
        // A retire proposal names no note of its own.
        .filter(|path| !path.is_empty())
        .collect()
}

/// Drop from `history` every page of a note in `written`, which shows the
/// note as it was before: going back to one and editing it would save the
/// old text over the approved one. `note` gives the path of a page that is a
/// note, `None` for any other page, which stays.
pub fn forget_written<T>(
    history: &mut Vec<T>,
    written: &[String],
    note: impl Fn(&T) -> Option<&str>,
) {
    history.retain(|page| note(page).is_none_or(|path| !written.iter().any(|w| w == path)));
}

/// Which tabs must load their note again when next shown: each tab, given
/// its page (a note's path, or `None` for any other page), that is not the
/// `active` one and shows a note in `written`. Such a tab holds the note as
/// it was, and an edit there would save that over the approved text. The
/// active tab's slot is an old copy; the page on screen is dealt with apart.
pub fn to_reload<'a>(
    pages: impl IntoIterator<Item = Option<&'a str>>,
    active: usize,
    written: &[String],
) -> Vec<bool> {
    pages
        .into_iter()
        .enumerate()
        .map(|(index, page)| {
            index != active && page.is_some_and(|path| written.iter().any(|w| w == path))
        })
        .collect()
}

/// Whether the app itself is busy with work that may add proposals to the
/// open repository: its own sync, and the loading of the open repository's
/// notes. `marked` says that the work running now is such work; a report
/// that loads is not. Counts that rise meanwhile are the app's own doing;
/// once the queue has loaded, it is what later counts are measured from
/// ([`loaded`]).
pub fn own_work(marked: bool, busy: Option<&str>) -> bool {
    marked && busy.is_some()
}

/// The repositories to tell the user about: those whose count rose between
/// `before` and `after` ([`crate::status::rises`]), less the open one while
/// the app's own work runs, since the app knows of those proposals itself.
/// Each is its id, its new count and by how much it rose.
pub fn news(
    before: Option<&HashMap<String, usize>>,
    after: &HashMap<String, usize>,
    open: Option<&str>,
    own_work: bool,
) -> Vec<(String, usize, usize)> {
    crate::status::rises(before, after)
        .into_iter()
        .filter(|(id, _, _)| !(own_work && open == Some(id.as_str())))
        .collect()
}

/// Take the queue the app loaded for the open repository `open` as what its
/// news is measured from: `pending` is how many proposals it holds, for the
/// counts, or which, for the ids. What the app loaded itself is no news,
/// however fast its sync ran. Nothing changes before the first answer that
/// says what waits.
pub fn loaded<T>(known: &mut Option<HashMap<String, T>>, open: &str, pending: T) {
    if let Some(known) = known {
        known.insert(open.to_string(), pending);
    }
}

/// Take an answer of `GET /v1/status` into what the app knows, the counts or
/// the ids: each repository in it gets its new value, and one it leaves out
/// keeps the value known before. On slow storage the backend leaves out what
/// it did not count in time, rather than give a count that may be older than
/// what the app loaded since ([`loaded`]).
pub fn take_counts<T>(known: &mut Option<HashMap<String, T>>, answer: HashMap<String, T>) {
    match known {
        Some(known) => known.extend(answer),
        None => *known = Some(answer),
    }
}

/// The repositories to tell the user about, by the ids of what waits: those
/// where `after` names a proposal that `before` did not, less the open one
/// while the app's own work runs. Each is its id, how many wait now and how
/// many of them are new. Only a repository in both; with no `before`, which
/// is the first answer that names proposals, there is nothing to compare.
///
/// Unlike a count that rose ([`news`]), this also sees a proposal that took
/// the place of a pending one for the same note, and one that came while
/// another left: the count stays, and the user still has something new to
/// review.
pub fn arrivals(
    before: Option<&HashMap<String, BTreeSet<String>>>,
    after: &HashMap<String, BTreeSet<String>>,
    open: Option<&str>,
    own_work: bool,
) -> Vec<(String, usize, usize)> {
    let Some(before) = before else {
        return Vec::new();
    };
    let mut arrivals: Vec<(String, usize, usize)> = after
        .iter()
        .filter(|(id, _)| !(own_work && open == Some(id.as_str())))
        .filter_map(|(id, now)| {
            let new = now.difference(before.get(id)?).count();
            (new > 0).then(|| (id.clone(), now.len(), new))
        })
        .collect();
    arrivals.sort();
    arrivals
}

/// Whether the queue the app holds for the open repository must load again:
/// `answer`, the ids the status names for it, is not what the `queue` holds,
/// and no reload was started for this answer yet (`asked_for`). A proposal
/// that left the queue, replaced or decided elsewhere, would otherwise stay
/// in it and fail to open.
///
/// One reload for each answer: the queue is read from whole proposal files
/// and the status from their first fields, so a file that cannot be read
/// would keep the two apart, and the app would load every 5 s for nothing.
pub fn stale(
    queue: &[String],
    answer: Option<&BTreeSet<String>>,
    asked_for: Option<&BTreeSet<String>>,
) -> bool {
    let Some(answer) = answer else {
        return false;
    };
    let same = queue.len() == answer.len() && queue.iter().all(|id| answer.contains(id));
    !same && asked_for != Some(answer)
}

/// How many new proposals the notice of each repository says, so that a
/// rise while that notice is still before the user adds to it.
#[derive(Debug, Default)]
pub struct Told(HashMap<String, usize>);

impl Told {
    /// What the notice of the repository `id` says after a rise of
    /// `increase`: added to what it said while it is `live`
    /// ([`crate::toasts::Toasts::live`]), else the rise alone.
    pub fn rose(&mut self, id: &str, increase: usize, live: bool) -> usize {
        let before = if live {
            self.0.get(id).copied().unwrap_or(0)
        } else {
            0
        };
        let total = before + increase;
        self.0.insert(id.to_string(), total);
        total
    }
}

/// What the app keeps of the review page and of the counts beside it.
#[derive(Debug, Default)]
pub struct State {
    pub selection: Selection,
    /// The proposal whose detail was asked for last; a detail that arrives
    /// for another is dropped.
    pub wanted: Option<String>,
    /// How many proposals wait in each repository, as `GET /v1/status` last
    /// said; `None` before the first answer and from an older backend.
    pub counts: Option<HashMap<String, usize>>,
    /// Which proposals wait in each repository, by id, as the status last
    /// said or as the app loaded them; `None` before the first answer that
    /// names them and from a backend that only counts. News is told by
    /// these when they are known ([`arrivals`]), else by the counts.
    pub ids: Option<HashMap<String, BTreeSet<String>>>,
    /// The repository and the answer the queue was last loaded again for
    /// ([`stale`]).
    pub reloaded_for: Option<(String, BTreeSet<String>)>,
    /// Whether the app's own work ran when the status was last asked for.
    pub asked_during_own_work: bool,
    /// Whether the work the app runs now is its own sync or the loading of
    /// the open repository's notes ([`own_work`]).
    pub own_work: bool,
    /// The error a proposal that did not load left on the page; the next
    /// proposal that loads takes it away.
    pub load_error: Option<String>,
    /// How many new proposals each repository's notice says.
    pub told: Told,
    /// The notes the open proposal would delete, by vault path, when it is
    /// a retire proposal; empty for any other.
    pub retire: Vec<String>,
    /// The notes of [`State::retire`] the user left out: they stay, as
    /// history, when the proposal is approved.
    pub keep: BTreeSet<String>,
    /// Who decides proposals, read when the page opens: the page is drawn
    /// every frame and must not read a file each time.
    pub mode: Mode,
}

/// Whether every proposal is applied as it is made, so that one a status
/// poll sees waiting is no news for the user: under approve everything the
/// backend applies a proposal just after the sync that made it, and a poll in
/// between sees it wait.
pub fn applied_at_once(mode: Mode) -> bool {
    mode == Mode::ApproveAll
}

/// The line the review page heads with while every proposal is approved as
/// it is made; none in any other mode.
pub fn approve_all_notice(mode: Mode) -> Option<&'static str> {
    (mode == Mode::ApproveAll)
        .then_some("Approve everything is on: new proposals are applied without review.")
}

#[cfg(test)]
mod tests;
