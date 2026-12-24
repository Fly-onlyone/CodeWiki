---
tags: [core, codelore-app, module]
---

# Review Module

> The review queue as the app keeps it: the pending proposals, which of them are selected, which opens after a decision, and what the user is told.

## What it does

This module is the state and rules behind the review queue, with no UI. A proposal is a suggested change that waits for a person to approve or reject it. Three kinds exist (`Kind`): a sync proposal, made when the code under a hand-edited note changed; an agent proposal, made when a coding agent explained such a note; and a retire proposal, which offers to delete notes about code that is gone. The module keeps the list of pending proposals (`Item`), which ones are selected (`Selection`), which proposal opens next after a decision, what the user is told, and how the app tells that new proposals arrived. The page itself is drawn in [[Review View Module]].

## Source

- `crates/codelore-app/src/review.rs` — module `codelore_app::review`

## How it works

`pending` reads the backend's proposal list and keeps only pending items. `held_in` reads the `held` field: a reviewer agent can leave a proposal for the person, and the page says who held it and why.

Selection works like a file list: a plain click selects one row and opens it, Ctrl toggles a row, Shift selects the range from the last clicked row (Shift wins over Ctrl), and the header checkbox shows all, none or some.

The buttons act on `targets`: the selection if it holds anything, else the open proposal. After a decision, `after_decision` keeps the open proposal if it still waits, else picks the next undecided one (`next_after`), then the first.

A retire proposal names no note of its own. `retire_notes` lists the notes it would delete, the user can leave some out, and `retire_label` words the approve button.

`decided_notices` turns results into toasts: a success notice for what went through, and a warning that lists each failure. A retire approval that left notes in place is a warning too.

`clash_warning` warns when a sync and an agent proposal for one note are both selected. An approval changes note text on disk: `written` lists the notes written, `forget_written` removes their old pages from tab history, and `to_reload` marks other tabs to reload.

News is told by proposal id. `arrivals` reports a repository when the newest status answer names an id the earlier one did not, so it also sees a proposal that replaced another. A backend that only counts is served by `news`. `stale` tells the app to reload the queue when the status names other ids than it holds, once for each answer.

`applied_at_once` is true only under approve everything, where the backend applies each proposal just after its sync: the view then tells no new review.

## Items

- `pub fn held_in(proposal: &Value) -> Option<Held>` — the `held` of a proposal's JSON. A proposal without it, and so one from a backend that knows no review modes, has none. A held without `by` is the reviewer's, and one without a reason says so.
- `pub fn retire_notes(detail: &Value) -> Vec<String>` — the notes a retire proposal would delete, by vault path, from what `GET /v1/repos/{id}/proposals/{pid}` answered; none for any other proposal.
- `pub fn retire_label(notes: usize, kept: usize) -> Option<String>` — the label of the button that deletes the notes of a retire proposal of `notes` notes, `kept` of which the user left out. `None` when that leaves none to delete: only the button that keeps them all has a use then.
- `pub fn pending(proposals: &Value) -> Vec<Item>` — the pending proposals in what `GET /v1/repos/{id}/proposals` answered, in its order. A proposal with no kind is a sync's, as on the backend.
- `after_decision` — the proposal to show once the queue has been loaded again after a decision. `order` is the queue before, `pending` after. The open one stays when it was not decided and still waits; otherwise the next one (`next_after`), and the first of the queue when that finds none. `None` only when nothing waits.
- `pub fn clash_warning(items: &[Item], selection: &Selection) -> Option<String>` — the warning shown while the selection holds a sync's and an agent's proposal for the same note: approving both writes one, and the other no longer fits the note. `None` when there is no such pair.
- `pub fn counts(items: &[Item], selected: usize) -> Vec<String>` — the lines of the details pane beside the queue.
- `pub fn decided_notices(approve: bool, results: &[DecideResult], items: &[Item]) -> Vec<Notice>` — what the user is told after a decision: what went through, and a warning that lists what did not. `items` is the queue before the decision, for the names of the notes.
- `pub fn rise_key(id: &str) -> String` — the key of the notice that new proposals wait in the repository `id`.
- `pub fn rise_notice(id: &str, name: &str, increase: usize) -> Notice` — the notice that new proposals wait in the repository `id`, named `name`.
- `targets` — what a decision acts on: the selection whenever it holds anything, the open proposal only while nothing is selected. A selection of the open proposal alone is that proposal, and so is a selection of the one whose detail is `loading`, which a plain click on its row is about to open. Only what waits in `order` counts.
- `pub fn written(approve: bool, results: &[DecideResult], items: &[Item]) -> Vec<String>` — the notes an approval wrote, by vault path: none for a rejection.
- `forget_written` — drop from `history` every page of a note in `written`, which shows the note as it was before: going back to one and editing it would save the old text over the approved one. `note` gives the path of a page that is a note, `None` for any other page, which stays.
- `pub fn own_work(marked: bool, busy: Option<&str>) -> bool` — whether the app itself is busy with work that may add proposals to the open repository: its own sync, and the loading of the open repository's notes. `marked` says that the work running now is such work; a report that loads is not. Counts that rise meanwhile are the app's own doing; once the queue has loaded, it is what later counts are measured from (`loaded`).
- `news` — the repositories to tell the user about: those whose count rose between `before` and `after` (`crate::status::rises`), less the open one while the app's own work runs, since the app knows of those proposals itself. Each is its id, its new count and by how much it rose.
- `pub fn loaded<T>(known: &mut Option<HashMap<String, T>>, open: &str, pending: T)` — take the queue the app loaded for the open repository `open` as what its news is measured from: `pending` is how many proposals it holds, for the counts, or which, for the ids. What the app loaded itself is no news, however fast its sync ran. Nothing changes before the first answer that says what waits.
- `pub fn take_counts<T>(known: &mut Option<HashMap<String, T>>, answer: HashMap<String, T>)` — take an answer of `GET /v1/status` into what the app knows, the counts or the ids: each repository in it gets its new value, and one it leaves out keeps the value known before. On slow storage the backend leaves out what it did not count in time, rather than give a count that may be older than what the app loaded since (`loaded`).
- `arrivals` — the repositories to tell the user about, by the ids of what waits: those where `after` names a proposal that `before` did not, less the open one while the app's own work runs. Each is its id, how many wait now and how many of them are new. Only a repository in both; with no `before`, which is the first answer that names proposals, there is nothing to compare. Unlike a count that rose (`news`), this also sees a proposal that took the place of a pending one for the same note, and one that came while another left: the count stays, and the user still has something new to review.
- `pub fn applied_at_once(mode: Mode) -> bool` — whether every proposal is applied as it is made, so that one a status poll sees waiting is no news for the user: under approve everything the backend applies a proposal just after the sync that made it, and a poll in between sees it wait.
- `pub fn approve_all_notice(mode: Mode) -> Option<&'static str>` — the line the review page heads with while every proposal is approved as it is made; none in any other mode.

And 15 more items.

## Depends on

- [[Selection]] — uses `Selection`, `in_order`, `retain`
- [[cl-client]] — uses `DecideResult`
- [[Proposal Review Module]] — uses `Mode`
- [[Status Module]] — uses `rises`
- [[Toasts Module]] — uses `Notice`

## Used by

- [[codelore-app]] — from `AppView`, `click_review_row`, `decide_review`, `forget_written_notes`
- [[Selection]] — from `click`, `retain`
- [[Live Module]] — from `push_held`

## Tested by

34 tests in `crates/codelore-app/src/review/tests.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/live/tests/mod.rs`

```sh
cargo test -p codelore-app review::tests::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app live::tests::
```

## What the tests protect

The unit tests in `crates/codelore-app/src/review/tests.rs` work on data in and data out, with no window and no backend. They hold:

- The queue: only pending proposals are listed, in the backend's order. A missing kind means a sync, and an entry with no id is skipped. A held proposal names who held it and why, with a default for each.
- A retire proposal has a name and a count line of its own, its notes are read from its detail, its approve button says what is deleted and kept, and its toasts have their own words, including for notes that stay.
- Selection and what a decision acts on: the selection when it holds anything, else the open proposal. What no longer waits is never decided.
- What opens next after a decision, the clash warning, the exact toasts, which notes an approval wrote, and that their old pages leave the history and other tabs reload.
- The approve everything line and `applied_at_once` apply to that mode only.
- News: the app's own work is not news, what the app loaded itself is the baseline, a slow status answer keeps the old value, a replaced proposal counts as new, the queue reloads once for each differing answer, and rises add up only while their notice is live.

The tests in `crates/codelore-app/src/live/tests/mod.rs` check the pages built from proposals, such as the held warning and the retire list, not the rules here. `crates/codelore-app/src/app/tests.rs` checks nothing about the queue.

Unprotected: the clicks and requests in `AppView` and the review view, that the view skips the toast when `applied_at_once` holds, and real backend answers.

## Gotchas

- Approving a sync and an agent proposal for one note writes only one. The other no longer fits, so the clash warning appears.
- Under approve everything no new-review toast is told (`applied_at_once`), though the queue still reloads.
- The app's own work is not news. While its own sync or note load runs (`own_work`), new proposals in the open repository are ignored, and `loaded` moves the baseline to what the app loaded itself.
- With no earlier answer that names proposals, `arrivals` returns nothing. The first answer is only a baseline.
- A status answer may leave a repository out on slow storage. `take_counts` keeps the old value for it rather than replace it with a guess.
- `stale` allows one reload for each answer. A proposal file that cannot be read would keep queue and status apart, and the app would otherwise reload every 5 seconds for nothing.
- A selection of only the open proposal, or of the one still loading, counts as that proposal.
- Notice keys are fixed (decided, failed, and one per repository), so a new notice replaces the last of its kind. Rise notices are throttled because the status poll repeats every few seconds.

## See also

- [[_index]]
- [[codelore-app]]
