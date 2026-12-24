use serde_json::json;

use super::*;

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

fn item(id: &str, note: &str, kind: Kind) -> Item {
    Item {
        id: id.into(),
        note_path: format!("01-Core/{note}.md"),
        kind,
        reason: "source changed".into(),
        held: None,
    }
}

fn ok(id: &str, note: &str) -> DecideResult {
    DecideResult {
        id: id.into(),
        ok: true,
        note_path: Some(format!("01-Core/{note}.md")),
        error: None,
    }
}

fn failed(id: &str, error: &str) -> DecideResult {
    DecideResult {
        id: id.into(),
        ok: false,
        note_path: None,
        error: Some(error.into()),
    }
}

#[test]
fn the_queue_lists_pending_proposals_in_the_backends_order() {
    let queue = pending(&json!([
        {"id": "parser-1", "note_path": "01-Core/Parser.md", "status": "pending",
         "kind": "sync", "reason": "source changed"},
        {"id": "lexer-1", "note_path": "01-Core/Lexer.md", "status": "approved"},
        {"id": "lexer-agent-2", "note_path": "01-Core/Lexer.md", "status": "pending",
         "kind": "agent", "reason": "claude-code explained this note"},
        // From before proposals had a kind: a sync's.
        {"id": "old-3", "note_path": "Old.md", "status": "pending"},
        {"note_path": "NoId.md", "status": "pending"},
    ]));
    assert_eq!(
        queue,
        vec![
            Item {
                id: "parser-1".into(),
                note_path: "01-Core/Parser.md".into(),
                kind: Kind::Sync,
                reason: "source changed".into(),
                held: None,
            },
            Item {
                id: "lexer-agent-2".into(),
                note_path: "01-Core/Lexer.md".into(),
                kind: Kind::Agent,
                reason: "claude-code explained this note".into(),
                held: None,
            },
            Item {
                id: "old-3".into(),
                note_path: "Old.md".into(),
                kind: Kind::Sync,
                reason: String::new(),
                held: None,
            },
        ]
    );
    assert!(pending(&json!("nonsense")).is_empty());
    assert_eq!(queue[0].name(), "Parser");
    assert_eq!(note_name("Old.md"), "Old");
    assert_eq!(note_name("a/b/c"), "c");
    assert_eq!((Kind::Sync.label(), Kind::Agent.label()), ("Sync", "Agent"));
}

fn retire_item() -> Item {
    Item {
        id: "retire-1".into(),
        note_path: String::new(),
        kind: Kind::Retire,
        reason: "2 notes describe code that is gone".into(),
        held: None,
    }
}

#[test]
fn a_held_proposal_names_who_held_it_and_why() {
    let queue = pending(&json!([
        {"id": "a-1", "note_path": "A.md", "status": "pending", "kind": "agent",
         "reason": "r", "held": {"by": "claude-code", "reason": "the code no longer calls it", "at": "2026-12-10"}},
        {"id": "b-2", "note_path": "B.md", "status": "pending", "kind": "sync", "reason": "r"},
        {"id": "c-3", "note_path": "C.md", "status": "pending", "held": null},
        {"id": "d-4", "note_path": "D.md", "status": "pending", "held": {}},
    ]));
    let held = queue[0].held.as_ref().unwrap();
    assert_eq!(held.by, "claude-code");
    assert_eq!(held.reason, "the code no longer calls it");
    assert_eq!(
        held.text(),
        "claude-code held this for you: the code no longer calls it"
    );
    // A proposal without `held` still parses, as one nobody held.
    assert_eq!(queue[1].held, None);
    assert_eq!(queue[2].held, None);
    assert_eq!(
        queue[3].held.as_ref().unwrap().text(),
        "The reviewer held this for you: no reason was given"
    );
    let detail = json!({"proposal": {"held": {"by": "codex", "reason": "needs a person"}}});
    assert_eq!(
        held_in(&detail["proposal"]).unwrap().text(),
        "codex held this for you: needs a person"
    );
    assert_eq!(held_in(&json!({"id": "x"})), None);
}

#[test]
fn approving_everything_is_announced_only_in_that_mode() {
    assert!(approve_all_notice(Mode::ApproveAll).is_some());
    assert_eq!(approve_all_notice(Mode::Ask), None);
    assert_eq!(approve_all_notice(Mode::Auto), None);
}

#[test]
fn a_proposal_seen_waiting_is_news_unless_every_proposal_is_applied() {
    assert!(applied_at_once(Mode::ApproveAll));
    assert!(!applied_at_once(Mode::Ask));
    assert!(!applied_at_once(Mode::Auto));
}

#[test]
fn a_retire_proposal_is_listed_under_a_name_of_its_own() {
    let queue = pending(&json!([
        {"id": "retire-1", "note_id": "retire", "note_path": "", "status": "pending",
         "kind": "retire", "reason": "2 notes describe code that is gone"},
    ]));
    assert_eq!(queue, vec![retire_item()]);
    assert_eq!(queue[0].name(), RETIRE_NAME);
    assert_eq!(Kind::Retire.label(), "Retire");
    assert_eq!(
        counts(&[retire_item(), item("a", "Parser", Kind::Sync)], 0),
        [
            "2 waiting",
            "1 from a sync",
            "1 about notes of code that is gone"
        ]
    );
}

#[test]
fn the_notes_of_a_retire_proposal_are_read_from_its_detail() {
    let detail = json!({
        "proposal": {
            "id": "retire-1", "kind": "retire",
            "retire": [
                {"note_id": "adopted:06-Notes/A.md", "path": "06-Notes/A.md",
                 "base_hash": "h", "cited": ["legacy/a.cfg"]},
                {"note_id": "adopted:06-Notes/B.md", "path": "06-Notes/B.md",
                 "base_hash": "h", "cited": ["legacy/b.cfg"]},
            ]
        },
        "proposed": "# Notes about code that is gone\n", "patch": ""
    });
    assert_eq!(retire_notes(&detail), ["06-Notes/A.md", "06-Notes/B.md"]);
    // Any other proposal names none.
    assert!(retire_notes(&json!({"proposal": {"id": "p", "kind": "sync"}})).is_empty());
}

#[test]
fn the_approve_button_of_a_retire_proposal_says_what_goes_and_what_stays() {
    let label = |notes, kept| retire_label(notes, kept).unwrap();
    assert_eq!(label(301, 0), "Delete 301 notes");
    assert_eq!(label(1, 0), "Delete 1 note");
    assert_eq!(label(301, 3), "Delete 298 notes, keep 3");
    assert_eq!(label(2, 1), "Delete 1 note, keep 1");
    // With every note left out nothing is deleted. The other button keeps
    // them all, and two buttons for one thing would read the same.
    assert_eq!(retire_label(2, 2), None);
}

#[test]
fn a_decided_retire_proposal_is_told_in_its_own_words() {
    let items = [retire_item()];
    let done = [DecideResult {
        id: "retire-1".into(),
        ok: true,
        note_path: Some(String::new()),
        error: None,
    }];
    let approved = decided_notices(true, &done, &items);
    assert_eq!(approved.len(), 1);
    assert_eq!(
        approved[0].title,
        "Retired the notes about code that is gone"
    );
    assert_eq!(approved[0].action, None, "there is no one note to open");
    // A note its owner changed meanwhile is still there, and is named.
    let mut partly = done.clone();
    partly[0].error = Some("06-Notes/Old Service.md".into());
    let partly = decided_notices(true, &partly, &items);
    assert_eq!(partly[0].title, "Some notes about code that is gone stay");
    assert!(
        partly[0]
            .body
            .as_ref()
            .is_some_and(|body| body.contains("06-Notes/Old Service.md"))
    );
    let rejected = decided_notices(false, &done, &items);
    assert_eq!(rejected[0].title, "Kept the notes as history");
    // No page of a note is forgotten for it.
    assert!(written(true, &done, &items).is_empty());
}

#[test]
fn a_plain_click_selects_its_row_alone_and_opens_it() {
    let order = ids(&["a", "b", "c"]);
    let mut selection = Selection::default();
    selection.select_all(&order);
    assert_eq!(
        selection.click(&order, "b", Click::Plain),
        Some("b".to_string())
    );
    assert_eq!(selection.in_order(&order), ids(&["b"]));
    // A row the queue does not hold is not selected.
    assert_eq!(selection.click(&order, "z", Click::Plain), None);
    assert_eq!(selection.in_order(&order), ids(&["b"]));
}

#[test]
fn ctrl_click_and_the_checkbox_toggle_a_row() {
    let order = ids(&["a", "b", "c"]);
    let mut selection = Selection::default();
    selection.click(&order, "a", Click::Plain);
    assert_eq!(selection.click(&order, "c", Click::Toggle), None);
    assert_eq!(selection.in_order(&order), ids(&["a", "c"]));
    selection.click(&order, "a", Click::Toggle);
    assert_eq!(selection.in_order(&order), ids(&["c"]));
    selection.toggle("b");
    assert_eq!(selection.in_order(&order), ids(&["b", "c"]));
    selection.toggle("b");
    assert!(!selection.contains("b"));
    assert_eq!(selection.len(), 1);
}

#[test]
fn shift_click_selects_the_range_from_the_anchor() {
    let order = ids(&["a", "b", "c", "d", "e"]);
    let mut selection = Selection::default();
    selection.click(&order, "b", Click::Plain);
    assert_eq!(selection.click(&order, "d", Click::Range), None);
    assert_eq!(selection.in_order(&order), ids(&["b", "c", "d"]));
    // The anchor stays: a second range from it replaces the first.
    selection.click(&order, "a", Click::Range);
    assert_eq!(selection.in_order(&order), ids(&["a", "b"]));
    // A toggled row is the new anchor.
    selection.click(&order, "e", Click::Toggle);
    selection.click(&order, "c", Click::Range);
    assert_eq!(selection.in_order(&order), ids(&["c", "d", "e"]));
    // With no anchor, a range is the row alone.
    let mut fresh = Selection::default();
    fresh.click(&order, "c", Click::Range);
    assert_eq!(fresh.in_order(&order), ids(&["c"]));
    assert_eq!(Click::with_keys(false, false), Click::Plain);
    assert_eq!(Click::with_keys(true, false), Click::Toggle);
    assert_eq!(Click::with_keys(false, true), Click::Range);
    assert_eq!(Click::with_keys(true, true), Click::Range);
}

#[test]
fn the_header_checkbox_shows_all_none_or_some_and_toggles_all() {
    let order = ids(&["a", "b", "c"]);
    let mut selection = Selection::default();
    assert_eq!(selection.header(&order), Check::Unchecked);
    selection.toggle("b");
    assert_eq!(selection.header(&order), Check::Indeterminate);
    selection.toggle_all(&order);
    assert_eq!(selection.header(&order), Check::Checked);
    assert_eq!(selection.len(), 3);
    selection.toggle_all(&order);
    assert_eq!(selection.header(&order), Check::Unchecked);
    selection.select_all(&order);
    selection.clear();
    assert_eq!(selection.len(), 0);
    // An empty queue has nothing to select.
    assert_eq!(selection.header(&[]), Check::Unchecked);
}

#[test]
fn retain_drops_what_no_longer_waits() {
    let order = ids(&["a", "b", "c"]);
    let mut selection = Selection::default();
    selection.click(&order, "a", Click::Plain);
    selection.click(&order, "c", Click::Range);
    selection.retain(&ids(&["b", "d"]));
    assert_eq!(selection.in_order(&ids(&["b", "d"])), ids(&["b"]));
    // The anchor went with its row: a range starts afresh.
    let now = ids(&["b", "d"]);
    selection.click(&now, "d", Click::Range);
    assert_eq!(selection.in_order(&now), ids(&["d"]));
}

#[test]
fn the_next_proposal_is_after_the_current_else_before_it() {
    let order = ids(&["a", "b", "c", "d"]);
    assert_eq!(
        next_after(&order, &ids(&["b"]), Some("b")),
        Some("c".into())
    );
    assert_eq!(
        next_after(&order, &ids(&["b", "c"]), Some("b")),
        Some("d".into())
    );
    // Nothing after it: the nearest before.
    assert_eq!(
        next_after(&order, &ids(&["c", "d"]), Some("d")),
        Some("b".into())
    );
    assert_eq!(next_after(&order, &order, Some("b")), None);
    // No current one, or one the queue did not hold: the first left.
    assert_eq!(next_after(&order, &ids(&["a"]), None), Some("b".into()));
    assert_eq!(
        next_after(&order, &ids(&["a"]), Some("z")),
        Some("b".into())
    );
}

#[test]
fn after_a_decision_the_open_one_stays_or_the_next_opens() {
    let order = ids(&["a", "b", "c"]);
    // The open one was decided: the next.
    assert_eq!(
        after_decision(&order, &ids(&["a", "c"]), &ids(&["b"]), Some("b")),
        Some("c".into())
    );
    // Several others were decided: the open one stays.
    assert_eq!(
        after_decision(&order, &ids(&["a"]), &ids(&["b", "c"]), Some("a")),
        Some("a".into())
    );
    // A proposal gone for another reason is skipped too.
    assert_eq!(
        after_decision(&order, &ids(&["a"]), &ids(&["b"]), Some("b")),
        Some("a".into())
    );
    // A decision that failed leaves its proposal pending; the next opens.
    assert_eq!(
        after_decision(&order, &ids(&["a", "b", "c"]), &ids(&["b"]), Some("b")),
        Some("c".into())
    );
    // Only a new proposal is left: it opens.
    assert_eq!(
        after_decision(&order, &ids(&["n"]), &order, Some("a")),
        Some("n".into())
    );
    // Nothing waits.
    assert_eq!(after_decision(&order, &[], &ids(&["a"]), Some("a")), None);
}

#[test]
fn a_sync_and_an_agent_proposal_for_one_note_warn() {
    let items = [
        item("p-sync", "Parser", Kind::Sync),
        item("p-agent", "Parser", Kind::Agent),
        item("l-sync", "Lexer", Kind::Sync),
    ];
    let order: Vec<String> = items.iter().map(|item| item.id.clone()).collect();
    let mut selection = Selection::default();
    selection.select_all(&order);
    assert_eq!(
        clash_warning(&items, &selection).as_deref(),
        Some(
            "Parser: a sync and an agent proposal are both selected. Only one of them can be written, and the other will be superseded."
        )
    );
    selection.toggle("p-agent");
    assert_eq!(clash_warning(&items, &selection), None);
    let mut two_kinds_two_notes = Selection::default();
    two_kinds_two_notes.toggle("p-agent");
    two_kinds_two_notes.toggle("l-sync");
    assert_eq!(clash_warning(&items, &two_kinds_two_notes), None);
}

#[test]
fn the_details_count_what_waits() {
    let items = [
        item("a", "A", Kind::Sync),
        item("b", "B", Kind::Sync),
        item("c", "C", Kind::Agent),
    ];
    assert_eq!(
        counts(&items, 2),
        [
            "3 waiting",
            "2 from a sync",
            "1 from a coding agent",
            "2 selected"
        ]
    );
    assert_eq!(counts(&items[..1], 0), ["1 waiting", "1 from a sync"]);
    assert_eq!(counts(&[], 0), ["Nothing waits"]);
}

#[test]
fn one_approval_offers_its_note_and_several_are_counted() {
    let items = [
        item("a", "Parser", Kind::Sync),
        item("b", "Lexer", Kind::Agent),
    ];
    let one = decided_notices(true, &[ok("a", "Parser")], &items);
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].tone, Tone::Success);
    assert_eq!(one[0].title, "Written to Parser");
    assert_eq!(
        one[0].action,
        Some(("Open note".into(), Action::Note("01-Core/Parser.md".into())))
    );
    let several = decided_notices(true, &[ok("a", "Parser"), ok("b", "Lexer")], &items);
    assert_eq!(several.len(), 1);
    assert_eq!(several[0].title, "Approved 2");
    assert_eq!(several[0].action, None);
    let rejected = decided_notices(false, &[ok("a", "Parser")], &items);
    assert_eq!(rejected[0].title, "Rejected the proposal for Parser");
    assert_eq!(rejected[0].action, None);
    let rejected = decided_notices(false, &[ok("a", "Parser"), ok("b", "Lexer")], &items);
    assert_eq!(rejected[0].title, "Rejected 2");
    for notice in [&one[0], &several[0], &rejected[0]] {
        assert_eq!(notice.topic, Topic::Review, "{}", notice.title);
    }
}

#[test]
fn what_did_not_go_through_is_listed_in_a_warning() {
    let items = [
        item("a", "Parser", Kind::Sync),
        item("b", "Lexer", Kind::Agent),
    ];
    let mixed = decided_notices(
        true,
        &[
            ok("a", "Parser"),
            failed("b", "proposal b changed since it was proposed"),
        ],
        &items,
    );
    assert_eq!(mixed.len(), 2);
    assert_eq!(mixed[0].title, "Written to Parser");
    assert_eq!(mixed[1].tone, Tone::Warning);
    assert_eq!(mixed[1].title, "1 proposal was not approved");
    assert_eq!(
        mixed[1].body.as_deref(),
        Some("Lexer: proposal b changed since it was proposed")
    );
    assert_ne!(mixed[0].key, mixed[1].key);
    // The warning keeps the icon of its topic, in the warning's color.
    assert_eq!(mixed[1].topic, Topic::Review);
    let none = decided_notices(
        false,
        &[failed("a", "not pending"), failed("z", "no such proposal")],
        &items,
    );
    assert_eq!(none.len(), 1);
    assert_eq!(none[0].title, "2 proposals were not rejected");
    // A proposal the queue did not know is named by its id.
    assert_eq!(
        none[0].body.as_deref(),
        Some("Parser: not pending\nz: no such proposal")
    );
}

#[test]
fn new_proposals_are_told_with_a_way_to_the_review() {
    let one = rise_notice("r1", "alpha", 1);
    assert_eq!(one.key, "review:r1");
    assert_eq!(one.title, "1 new review in alpha");
    assert_eq!(one.topic, Topic::Review);
    assert_eq!(
        one.action,
        Some(("Open review".into(), Action::OpenReview("r1".into())))
    );
    assert_eq!(
        rise_notice("r1", "alpha", 3).title,
        "3 new reviews in alpha"
    );
}

#[test]
fn with_nothing_selected_the_buttons_decide_the_open_proposal() {
    let order = ids(&["a", "b", "c"]);
    let none = Selection::default();
    assert_eq!(
        targets(&order, &none, Some("b"), None),
        Targets::Open("b".into())
    );
    assert_eq!(
        Targets::Open("b".into()).labels(),
        Some(("Approve and write".to_string(), "Reject".to_string()))
    );
    assert_eq!(Targets::Open("b".into()).ids(), ids(&["b"]));
    // An open proposal that no longer waits, or none: nothing to decide.
    assert_eq!(targets(&order, &none, Some("z"), None), Targets::Nothing);
    assert_eq!(targets(&order, &none, None, None), Targets::Nothing);
    assert_eq!(Targets::Nothing.labels(), None);
    assert!(Targets::Nothing.ids().is_empty());
}

#[test]
fn a_selection_is_decided_and_never_the_open_proposal_beside_it() {
    let order = ids(&["a", "b", "c"]);
    // The open proposal selected alone is that proposal.
    let mut open_alone = Selection::default();
    open_alone.click(&order, "b", Click::Plain);
    assert_eq!(
        targets(&order, &open_alone, Some("b"), None),
        Targets::Open("b".into())
    );
    // One selected that is not the open one: that one, by count.
    let mut other = Selection::default();
    other.toggle("c");
    let one = targets(&order, &other, Some("b"), None);
    assert_eq!(one, Targets::Selected(ids(&["c"])));
    assert_eq!(one.ids(), ids(&["c"]));
    assert_eq!(
        one.labels(),
        Some(("Approve 1".to_string(), "Reject 1".to_string()))
    );
    // The same with nothing open, as after a detail that did not load.
    assert_eq!(
        targets(&order, &other, None, None),
        Targets::Selected(ids(&["c"]))
    );
    // Several, in the queue's order, whether or not the open one is
    // among them.
    let mut several = Selection::default();
    several.toggle("c");
    several.toggle("a");
    let both = targets(&order, &several, Some("b"), None);
    assert_eq!(both, Targets::Selected(ids(&["a", "c"])));
    assert_eq!(
        both.labels(),
        Some(("Approve 2".to_string(), "Reject 2".to_string()))
    );
    several.toggle("b");
    assert_eq!(
        targets(&order, &several, Some("b"), None),
        Targets::Selected(ids(&["a", "b", "c"]))
    );
    // What no longer waits is not decided.
    let gone = ids(&["a"]);
    assert_eq!(targets(&gone, &other, Some("b"), None), Targets::Nothing);
}

#[test]
fn the_row_whose_detail_loads_counts_as_the_open_one() {
    let order = ids(&["a", "b", "c"]);
    // A plain click on c while b is open: c is selected alone, and its
    // detail is on its way.
    let mut clicked = Selection::default();
    clicked.click(&order, "c", Click::Plain);
    let loading = targets(&order, &clicked, Some("b"), Some("c"));
    assert_eq!(loading, Targets::Open("c".into()));
    assert_eq!(
        loading.labels(),
        Some(("Approve and write".to_string(), "Reject".to_string()))
    );
    // Once it failed to load, nothing loads: the checked row, by count.
    assert_eq!(
        targets(&order, &clicked, Some("b"), None),
        Targets::Selected(ids(&["c"]))
    );
    // Another row loading changes nothing for a checked one.
    assert_eq!(
        targets(&order, &clicked, Some("b"), Some("a")),
        Targets::Selected(ids(&["c"]))
    );
    // Several selected stay several.
    clicked.toggle("a");
    assert_eq!(
        targets(&order, &clicked, Some("b"), Some("c")),
        Targets::Selected(ids(&["a", "c"]))
    );
}

#[test]
fn each_other_tab_on_a_written_note_loads_it_again() {
    let written = ids(&["01-Core/Parser.md", "01-Core/Eval.md"]);
    let pages = [
        // The active tab: its slot is an old copy.
        Some("01-Core/Parser.md"),
        None,
        Some("01-Core/Parser.md"),
        Some("01-Core/Lexer.md"),
        Some("01-Core/Eval.md"),
    ];
    assert_eq!(
        to_reload(pages, 0, &written),
        [false, false, true, false, true]
    );
    // Every tab is its own: each on Parser is marked.
    assert_eq!(
        to_reload([Some("01-Core/Parser.md"); 3], 1, &written),
        [true, false, true]
    );
    assert_eq!(to_reload(pages, 0, &[]), [false; 5]);
}

#[test]
fn an_approval_names_the_notes_it_wrote() {
    let items = [
        item("a", "Parser", Kind::Sync),
        item("b", "Lexer", Kind::Agent),
    ];
    let results = [
        ok("a", "Parser"),
        failed("b", "changed since"),
        // A backend that did not name the note: the queue's path.
        DecideResult {
            note_path: None,
            ..ok("b", "Lexer")
        },
    ];
    assert_eq!(
        written(true, &results, &items),
        ["01-Core/Parser.md", "01-Core/Lexer.md"]
    );
    // A rejection writes nothing.
    assert!(written(false, &results, &items).is_empty());
}

#[test]
fn the_history_forgets_the_notes_an_approval_wrote() {
    // A page: a note's path, or another page.
    let mut history = vec![
        Some("01-Core/Parser.md"),
        None,
        Some("01-Core/Lexer.md"),
        Some("01-Core/Parser.md"),
    ];
    forget_written(&mut history, &ids(&["01-Core/Parser.md"]), |page| *page);
    assert_eq!(history, vec![None, Some("01-Core/Lexer.md")]);
    forget_written(&mut history, &[], |page| *page);
    assert_eq!(history.len(), 2);
}

#[test]
fn the_apps_own_sync_is_no_news_in_the_open_repository() {
    // Marked work: the app's sync, the loading of the open repository.
    assert!(own_work(true, Some("Syncing wiki")));
    assert!(own_work(true, Some("Loading")));
    // A report loads under the same word, and is no such work.
    assert!(!own_work(false, Some("Loading")));
    assert!(!own_work(false, Some("Syncing wiki")));
    // A mark left from work that ended counts for nothing.
    assert!(!own_work(true, None));
    assert!(!own_work(false, None));
    let map = |pairs: &[(&str, usize)]| -> HashMap<String, usize> {
        pairs.iter().map(|(id, n)| (id.to_string(), *n)).collect()
    };
    let before = map(&[("open", 1), ("other", 0)]);
    let after = map(&[("open", 3), ("other", 2)]);
    assert_eq!(
        news(Some(&before), &after, Some("open"), false),
        vec![("open".to_string(), 3, 2), ("other".to_string(), 2, 2)]
    );
    assert_eq!(
        news(Some(&before), &after, Some("open"), true),
        vec![("other".to_string(), 2, 2)]
    );
    // The first answer is the baseline.
    assert!(news(None, &after, Some("open"), false).is_empty());
}

fn map(pairs: &[(&str, usize)]) -> HashMap<String, usize> {
    pairs.iter().map(|(id, n)| (id.to_string(), *n)).collect()
}

#[test]
fn what_the_app_loaded_itself_is_the_baseline() {
    // The poll before the app's sync saw one; the sync proposed two more,
    // and no poll ran while it did.
    let mut counts = Some(map(&[("open", 1), ("other", 0)]));
    loaded(&mut counts, "open", 3);
    assert_eq!(counts, Some(map(&[("open", 3), ("other", 0)])));
    let after = map(&[("open", 3), ("other", 0)]);
    assert!(news(counts.as_ref(), &after, Some("open"), false).is_empty());
    // What comes after the load is news, by what it added.
    let later = map(&[("open", 4), ("other", 0)]);
    assert_eq!(
        news(counts.as_ref(), &later, Some("open"), false),
        vec![("open".to_string(), 4, 1)]
    );
    // Before the first answer that counts there is no baseline to set.
    let mut none = None;
    loaded(&mut none, "open", 3);
    assert_eq!(none, None);
}

#[test]
fn an_answer_updates_the_counts_it_holds_and_keeps_the_others() {
    let mut known = None;
    take_counts(&mut known, map(&[("a", 1), ("b", 0)]));
    assert_eq!(known, Some(map(&[("a", 1), ("b", 0)])));
    // The app loaded b's queue itself, then a slow answer left b out.
    loaded(&mut known, "b", 3);
    let slow = map(&[("a", 2)]);
    assert_eq!(
        news(known.as_ref(), &slow, Some("b"), false),
        vec![("a".to_string(), 2, 1)]
    );
    take_counts(&mut known, slow);
    assert_eq!(known, Some(map(&[("a", 2), ("b", 3)])));
    // When b is counted again, it is measured from the load.
    let full = map(&[("a", 2), ("b", 3)]);
    assert!(news(known.as_ref(), &full, Some("b"), false).is_empty());
}

fn sets(pairs: &[(&str, &[&str])]) -> HashMap<String, BTreeSet<String>> {
    pairs
        .iter()
        .map(|(repo, ids)| {
            (
                repo.to_string(),
                ids.iter().map(|id| id.to_string()).collect(),
            )
        })
        .collect()
}

#[test]
fn a_proposal_the_app_did_not_know_is_news() {
    let before = sets(&[("open", &["a"]), ("other", &[]), ("calm", &["x", "y"])]);
    let after = sets(&[
        ("open", &["a", "b", "c"]),
        ("other", &["p"]),
        ("calm", &["x", "y"]),
    ]);
    assert_eq!(
        arrivals(Some(&before), &after, Some("open"), false),
        vec![("open".to_string(), 3, 2), ("other".to_string(), 1, 1)]
    );
    // The app's own sync is no news in the open repository.
    assert_eq!(
        arrivals(Some(&before), &after, Some("open"), true),
        vec![("other".to_string(), 1, 1)]
    );
    // The first answer that names proposals is the baseline.
    assert!(arrivals(None, &after, Some("open"), false).is_empty());
    // A repository seen for the first time has nothing to compare with.
    let fresh = sets(&[("new", &["n"])]);
    assert!(arrivals(Some(&before), &fresh, None, false).is_empty());
    // Proposals that only left are no news.
    let fewer = sets(&[("calm", &["x"])]);
    assert!(arrivals(Some(&before), &fewer, None, false).is_empty());
}

/// What a count that rose never saw: the count stays the same.
#[test]
fn a_proposal_that_replaced_another_is_news() {
    let before = sets(&[("repo", &["home-dc0105af8829", "unit-250dfb3ad1cd"])]);
    let after = sets(&[("repo", &["home-5741bea6e5ac", "unit-250dfb3ad1cd"])]);
    assert_eq!(
        arrivals(Some(&before), &after, None, false),
        vec![("repo".to_string(), 2, 1)]
    );
    // By the counts alone there is nothing to tell.
    assert!(
        news(
            Some(&map(&[("repo", 2)])),
            &map(&[("repo", 2)]),
            None,
            false
        )
        .is_empty()
    );
    // One left and another came, in two notes.
    let swapped = sets(&[("repo", &["home-dc0105af8829", "other-000000000001"])]);
    assert_eq!(
        arrivals(Some(&before), &swapped, None, false),
        vec![("repo".to_string(), 2, 1)]
    );
}

#[test]
fn the_loaded_queue_is_the_baseline_of_the_ids_too() {
    let mut known = Some(sets(&[("open", &["a"])]));
    let queue: BTreeSet<String> = ids(&["a", "b"]).into_iter().collect();
    loaded(&mut known, "open", queue);
    let after = sets(&[("open", &["a", "b"])]);
    assert!(arrivals(known.as_ref(), &after, Some("open"), false).is_empty());
    // An answer that leaves a repository out keeps what was known of it.
    take_counts(&mut known, sets(&[("other", &["p"])]));
    assert_eq!(
        known,
        Some(sets(&[("open", &["a", "b"]), ("other", &["p"])]))
    );
    // Before the first answer there is no baseline to set.
    let mut none: Option<HashMap<String, BTreeSet<String>>> = None;
    loaded(&mut none, "open", BTreeSet::new());
    assert_eq!(none, None);
}

#[test]
fn a_queue_that_is_not_what_the_status_names_loads_again_once() {
    let set = |ids: &[&str]| -> BTreeSet<String> { ids.iter().map(|id| id.to_string()).collect() };
    let queue = ids(&["a", "b"]);
    // The same proposals, in any order: nothing to load.
    assert!(!stale(&queue, Some(&set(&["b", "a"])), None));
    // One was replaced, one left, one came.
    assert!(stale(&queue, Some(&set(&["a", "c"])), None));
    assert!(stale(&queue, Some(&set(&["a"])), None));
    assert!(stale(&queue, Some(&set(&["a", "b", "c"])), None));
    assert!(stale(&[], Some(&set(&["a"])), None));
    // Asked for this very answer already: a file that cannot be read
    // must not make the app load every few seconds.
    let answer = set(&["a", "c"]);
    assert!(!stale(&queue, Some(&answer), Some(&answer)));
    // Another answer is asked for again.
    assert!(stale(&queue, Some(&set(&["a", "d"])), Some(&answer)));
    // The status left the repository out, or the backend only counts.
    assert!(!stale(&queue, None, None));
}

#[test]
fn rises_add_up_while_their_notice_is_live() {
    let mut told = Told::default();
    assert_eq!(told.rose("a", 1, false), 1);
    assert_eq!(told.rose("a", 2, true), 3);
    assert_eq!(told.rose("a", 1, true), 4);
    // Another repository has its own notice.
    assert_eq!(told.rose("b", 1, true), 1);
    // Once the notice is gone, a rise starts over.
    assert_eq!(told.rose("a", 1, false), 1);
}
