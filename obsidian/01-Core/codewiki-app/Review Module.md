---
tags: [core, codewiki-app, module]
---

# Review Module

> The review queue as the app keeps it: the pending proposals, which of them are selected, which opens after a decision, and what the user is told.

## What it does

This module is the state and rules behind the review queue, with no UI. A proposal is a suggested change that waits for a person to approve or reject it. Three kinds exist (`Kind`): a sync proposal, made when the code under a hand-edited note changed; an agent proposal, made when a coding agent explained such a note; and a retire proposal, which offers to delete notes about code that is gone. The module keeps the list of pending proposals (`Item`), which ones are selected (`Selection`), which proposal opens next after a decision, what the user is told, and how the app tells that new proposals arrived. The page itself is drawn in [[Review View Module]].

## Source

- `crates/codewiki-app/src/review.rs` — module `codewiki_app::review`

## How it works

`pending` reads the backend's proposal list and keeps only items with status pending. A proposal with no kind counts as a sync.

Selection works like a file list. A plain click selects one row and opens it. Ctrl toggles a row. Shift selects the range from the last clicked row (Shift wins over Ctrl). The header checkbox shows all, none or some.

The buttons act on `targets`: the selection if it holds anything, else the open proposal. After a decision, `after_decision` keeps the open proposal if it still waits, else `next_after` picks the next undecided one, then the nearest one before it, then the first of the queue.

A retire proposal names no note of its own. `retire_notes` lists the notes it would delete, the user can leave some out, and `retire_label` words the approve button by the count.

`decided_notices` turns results into toasts: one success notice, one warning that lists each failure. `clash_warning` warns when a sync and an agent proposal for one note are both selected.

An approval changes note text on disk. `written` lists the notes written, `forget_written` removes their old pages from tab history, and `to_reload` marks other tabs to reload.

News is told by proposal id, not by count. `State::ids` holds which proposals wait in each repository. `arrivals` reports a repository when the newest status answer names an id that the earlier one did not. Unlike the older count rule (`news`, used when the backend only counts), it also sees a proposal that replaced another for the same note. `stale` tells the app to reload the queue when the status names other ids than the queue holds, once for each answer. `loaded` and `take_counts` keep the baseline. `Told` adds up rises while a notice is on screen.

## Items

- `pub fn retire_notes(detail: &Value) -> Vec<String>` — the notes a retire proposal would delete, by vault path, from what `GET /v1/repos/{id}/proposals/{pid}` answered; none for any other proposal.
- `pub fn retire_label(notes: usize, kept: usize) -> String` — the label of the button that approves a retire proposal of `notes` notes, `kept` of which the user left out.
- `pub fn pending(proposals: &Value) -> Vec<Item>` — the pending proposals in what `GET /v1/repos/{id}/proposals` answered, in its order. A proposal with no kind is a sync's, as on the backend.
- `pub fn next_after(order: &[String], decided: &[String], current: Option<&str>) -> Option<String>` — the proposal to open after a decision on `decided`: the first one after `current` in `order` that was not decided, else the nearest one before it, else none. With no `current`, or one not in `order`, the first that was not decided.
- `after_decision` — the proposal to show once the queue has been loaded again after a decision. `order` is the queue before, `pending` after. The open one stays when it was not decided and still waits; otherwise the next one (`next_after`), and the first of the queue when that finds none. `None` only when nothing waits.
- `pub fn clash_warning(items: &[Item], selection: &Selection) -> Option<String>` — the warning shown while the selection holds a sync's and an agent's proposal for the same note: approving both writes one, and the other no longer fits the note. `None` when there is no such pair.
- `pub fn counts(items: &[Item], selected: usize) -> Vec<String>` — the lines of the details pane beside the queue.
- `pub fn decided_notices(approve: bool, results: &[DecideResult], items: &[Item]) -> Vec<Notice>` — what the user is told after a decision: what went through, and a warning that lists what did not. `items` is the queue before the decision, for the names of the notes.
- `pub fn rise_key(id: &str) -> String` — the key of the notice that new proposals wait in the repository `id`.
- `pub fn rise_notice(id: &str, name: &str, increase: usize) -> Notice` — the notice that new proposals wait in the repository `id`, named `name`.
- `targets` — what a decision acts on: the selection whenever it holds anything, the open proposal only while nothing is selected. A selection of the open proposal alone is that proposal, and so is a selection of the one whose detail is `loading`, which a plain click on its row is about to open. Only what waits in `order` counts.
- `pub fn written(approve: bool, results: &[DecideResult], items: &[Item]) -> Vec<String>` — the notes an approval wrote, by vault path: none for a rejection.
- `forget_written` — drop from `history` every page of a note in `written`, which shows the note as it was before: going back to one and editing it would save the old text over the approved one. `note` gives the path of a page that is a note, `None` for any other page, which stays.
- `to_reload` — which tabs must load their note again when next shown: each tab, given its page (a note's path, or `None` for any other page), that is not the `active` one and shows a note in `written`. Such a tab holds the note as it was, and an edit there would save that over the approved text. The active tab's slot is an old copy; the page on screen is dealt with apart.
- `pub fn own_work(marked: bool, busy: Option<&str>) -> bool` — whether the app itself is busy with work that may add proposals to the open repository: its own sync, and the loading of the open repository's notes. `marked` says that the work running now is such work; a report that loads is not. Counts that rise meanwhile are the app's own doing; once the queue has loaded, it is what later counts are measured from (`loaded`).
- `news` — the repositories to tell the user about: those whose count rose between `before` and `after` (`crate::status::rises`), less the open one while the app's own work runs, since the app knows of those proposals itself. Each is its id, its new count and by how much it rose.
- `pub fn loaded<T>(known: &mut Option<HashMap<String, T>>, open: &str, pending: T)` — take the queue the app loaded for the open repository `open` as what its news is measured from: `pending` is how many proposals it holds, for the counts, or which, for the ids. What the app loaded itself is no news, however fast its sync ran. Nothing changes before the first answer that says what waits.
- `pub fn take_counts<T>(known: &mut Option<HashMap<String, T>>, answer: HashMap<String, T>)` — take an answer of `GET /v1/status` into what the app knows, the counts or the ids: each repository in it gets its new value, and one it leaves out keeps the value known before. On slow storage the backend leaves out what it did not count in time, rather than give a count that may be older than what the app loaded since (`loaded`).
- `arrivals` — the repositories to tell the user about, by the ids of what waits: those where `after` names a proposal that `before` did not, less the open one while the app's own work runs. Each is its id, how many wait now and how many of them are new. Only a repository in both; with no `before`, which is the first answer that names proposals, there is nothing to compare. Unlike a count that rose (`news`), this also sees a proposal that took the place of a pending one for the same note, and one that came while another left: the count stays, and the user still has something new to review.
- `stale` — whether the queue the app holds for the open repository must load again: `answer`, the ids the status names for it, is not what the `queue` holds, and no reload was started for this answer yet (`asked_for`). A proposal that left the queue, replaced or decided elsewhere, would otherwise stay in it and fail to open. One reload for each answer: the queue is read from whole proposal files and the status from their first fields, so a file that cannot be read would keep the two apart, and the app would load every 5 s for nothing.

And 11 more items.

## Depends on

- [[Selection]] — uses `Selection`, `in_order`, `retain`
- [[cw-client]] — uses `DecideResult`
- [[Status Module]] — uses `rises`
- [[Toasts Module]] — uses `Notice`

## Used by

- [[codewiki-app]] — from `AppView`, `click_review_row`, `decide_review`, `forget_written_notes`
- [[Selection]] — from `click`, `retain`
- [[Instance Module]] — from `listen`
- [[Notifier Module]] — from `start`

## Tested by

31 tests inline in `crates/codewiki-app/src/review.rs`.

```sh
cargo test -p codewiki-app review::
```

## What the tests protect

The tests are plain unit tests on data in and data out, with no window and no backend. They hold:

- The queue: only pending proposals are listed, in the backend's order. A missing kind means a sync, and an entry with no id is skipped. A retire proposal has a name and a count line of its own, its notes are read from its detail, and its approve button says what is deleted and what is kept.
- Selection: plain click, Ctrl toggle, Shift range (Shift wins over Ctrl), the header checkbox, and dropping rows that stopped waiting together with a stale anchor.
- What a decision acts on: the selection when it holds anything, else the open proposal. A selection of only the open or the loading proposal counts as that proposal, and what no longer waits is never decided.
- What opens next after a decision, including failures, decisions made elsewhere, and an empty queue.
- The clash warning for a sync and an agent proposal on one note, and the exact toasts after a decision, with the warning that lists each failure.
- Which notes an approval wrote, that their old pages leave the history, and that other tabs on them reload.
- News: the app's own work is not news, what the app loaded itself is the baseline, a slow status answer keeps the old value, a proposal that replaced another counts as new where a bare count would miss it, the queue reloads once for each differing answer, and rises add up only while their notice is live.

Not protected: the clicks and requests in `AppView` and the review view, the timing of the status poll, and real backend answers, since the tests use hand-written JSON.

## Gotchas

- Approving a sync and an agent proposal for one note writes only one. The other no longer fits, so the clash warning appears.
- The app's own work is not news. While its own sync or note load runs (`own_work`), new proposals in the open repository are ignored, and `loaded` moves the baseline to what the app loaded itself.
- With no earlier answer that names proposals, `arrivals` returns nothing. The first answer is only a baseline.
- A status answer may leave a repository out on slow storage. `take_counts` keeps the old value for it rather than replace it with a guess.
- `stale` allows one reload for each answer. A proposal file that cannot be read would keep queue and status apart, and the app would otherwise reload every 5 seconds for nothing.
- A selection of only the open proposal, or of the one still loading, counts as that proposal.
- Notice keys are fixed (decided, failed, and one per repository), so a new notice replaces the last of its kind. Rise notices are throttled because the status poll repeats every few seconds.

## See also

- [[_index]]
- [[codewiki-app]]
