---
tags: [core, codelore-app, module]
---

# Review View Module

> The review page as the app's view draws and runs it.

## What it does

A proposal is a change that waits for the owner to approve or reject it. A sync makes one when the code under a note the owner edited by hand changed, and a coding agent makes one when it explains such a note. A retire proposal offers to delete notes about code that is gone. This module is the review page of the app: it draws the queue of waiting proposals and runs the decisions.

The queue is at the left, each row with a checkbox, the note's name and, under it, one chip and the reason the proposal was made. The chip shows the kind. A proposal that a reviewer agent held for the owner shows a Held chip in place of it; when such a row has no reason, the line shows the kind. The open proposal is at the right, with the approve and reject buttons above it. While the mode is Approve everything, a red alert above them says new proposals are applied without review. A click on a row shows its proposal in place, with no history entry. After a decision the queue loads again quietly and the next proposal opens.

In a narrow window the details pane steps aside on this page, so the open proposal keeps room (`details_make_way`).

The status poll names what waits in every repository, and new proposals are told to the user (`take_proposal_counts`). What is selected, what opens next and what the user is told is worked out in [[Review Module]].

## Source

- `crates/codelore-app/src/review_view.rs` — module `codelore_app::review_view`

## How it works

Showing: `show_review` selects the first proposal alone and calls `show_proposal`. That sends a quiet GET for the proposal and remembers it as wanted. When the answer arrives, it is dropped if another proposal was asked for since, or the repository changed. With `Show::InPlace` it is also dropped if the user left the page.

Clicking: `click_review_row` updates the selection and opens the row in place when a click chose a new proposal. `review_clash` warns when a sync and an agent proposal for one note are both selected.

Retire proposals: `review_retire` lists the notes the proposal would delete, each with a check box. A ticked note is deleted; an unticked one is kept as history.

Deciding: `decide_review` takes the ids from `review_targets` and runs `decide` off the UI thread. `decide` uses the proposal's own route for one id and `Backend::decide_proposals` for several. A retire proposal always goes by its own route, which alone takes the notes to keep. When results return, notices are shown, pages of written notes are forgotten in every tab, and `after_decision` picks the next proposal or the empty page.

News: `take_proposal_counts` gets the status counts and, from a newer backend, the proposal ids. With ids it asks `review::arrivals`; with counts only, `review::news`. Each repository with news normally gets a toast, never more than what waits. Under approve everything there is none: when news came, the view reads the mode file and asks `review::applied_at_once`, because the backend applies such a proposal just after its sync. With counts only, the queue still loads again. `reload_stale_queue` reloads the open repository's queue when it differs from the ids the status names. It stays out while the app is busy, and a page whose proposal is gone moves to the next one.

## Items

- `pub const QUEUE_WIDTH: f32` — the widest the queue beside the open proposal gets.
- `const QUEUE_MIN: f32` — the narrowest the queue gets: its rows still show a note's name.
- `const QUEUE_SHARE: f32` — the share of the centre pane the queue takes between those two. At a fixed 300 the queue left the open proposal about 100 in a narrow window, and "Proposed change" broke inside its words.
- `pub(crate) fn queue_width(center: f32) -> f32` — how wide the queue is in a centre pane `center` wide: a share of it, no wider than `QUEUE_WIDTH` and no narrower than `QUEUE_MIN`, nor than the pane itself.
- `const PROPOSAL_MIN: f32` — the least the open proposal keeps beside the queue before the details pane makes way: "Proposed change", a note's path and a diff line.
- `pub(crate) fn details_make_way(review: bool, center: f32) -> bool` — whether the details pane makes way for the open proposal: on the review page (`review`), whose details only repeat the queue's counts, when a centre pane `center` wide with the details shown would leave the proposal less than `PROPOSAL_MIN` beside the queue. In a 992 wide window with the sidebar it had about 250, and its text wrapped word by word (VM test 2026-12-17).
- `const QUEUE_HEAD: f32` — the row above the queue, with the checkbox that selects every row: `ListSubheader.js`, `lineHeight: '48px'`.
- `const RETIRE_LIST_HEIGHT: f32` — how tall the list of a retire proposal's notes grows before it scrolls: the text of the proposal under it must stay in sight.
- `pub(crate) enum Show` — where the review page shows a proposal.
- `fn empty_review() -> Page` — the review page when nothing waits.
- `struct QueueRow` — one row of the review queue. `ListItemButton` keeps a name to one line and puts a chip at its end; in a queue 190 px wide that left "Math..". The name here takes the row's width and may run to two lines, and the chip leads the line under it. The fill, the bar and the ripple follow the list's rows.
- `decide` — decide the proposals `ids` of the repository `repo`. One goes by its own route, which every backend has, and a refusal is its result; several go in one call, which an older backend refuses with an error that says so. Blocks; run it off the UI thread. `keep` names a retire proposal among them and the notes of it to keep: only its own route takes those, so it goes there by itself and the others as before; the results come back in the order of `ids`.

## Depends on

- [[Backend]] — uses `Backend`, `decide_proposals`
- [[cl-client]] — uses `DecideResult`
- [[codelore-app]] — uses `Page`
- [[Live Module]] — uses `review_empty_page`

## Used by

- [[codelore-app]] — from `decide_review`, `reload_stale_queue`, `review_queue`, `review_queue_width`

## Tested by

2 tests inline in `crates/codelore-app/src/review_view.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app review_view::
cargo test -p codelore-app app::tests::
```

## What the tests protect

Two unit tests inside `crates/codelore-app/src/review_view.rs` hold the width rules of the page, with no window.

One holds `details_make_way`: on the review page, in a pane where the details would leave the proposal too little beside the queue, the details step aside. In a wider pane, or on any other page, they stay.

The other holds `queue_width`: a wide centre pane gives the queue its full width, a narrow pane gives it the least it may have, between the two it takes its share, and it is never wider than the pane or below zero. In the narrow case the open proposal keeps more room than a fixed width would have left it.

The app tests in `crates/codelore-app/src/app/tests.rs` check nothing about the review page.

What is unprotected is nearly all of the page. No test draws the queue or the buttons, opens a proposal, decides one, or runs `decide`. The rule that a retire proposal goes by its own route with its kept notes, the order of results, the reload of a stale queue and the news toasts are not checked. The pure rules in `crates/codelore-app/src/review.rs` carry their own tests; the code that joins them to the view is checked only by running the app. `review_queue` lays out its width from `QUEUE_SHARE`, `QUEUE_MIN` and `QUEUE_WIDTH` apart from `queue_width`, so the two can drift apart unnoticed.

## Gotchas

- The single-id route exists on every backend. The many-id call is refused by an older backend with an error that says so, so one proposal never depends on the newer call.
- `decide` blocks. Never call it on the UI thread.
- The queue reload runs once for each status answer. Otherwise a proposal file that cannot be read would cause a reload every 5 seconds.
- No reload and no notice for the open repository while the app's own sync or note load runs. It loads the queue itself when it ends.
- A backend that only sends counts misses a proposal that replaced another, because the count stays equal. That is why ids are preferred.
- The Approve and Reject buttons wrap onto two lines in a narrow window. Without that, Reject ran under the details pane where no click reached it (found at 1024x768 in the clean-Windows test).
- A proposal that fails to load sets an error, and the error is cleared again once a later proposal loads.
- With nothing waiting, the queue is not drawn at all and its width is zero.
- The review mode is read when the page opens, not on every frame, so a change made elsewhere shows after the page is opened again.

## See also

- [[_index]]
- [[codelore-app]]
