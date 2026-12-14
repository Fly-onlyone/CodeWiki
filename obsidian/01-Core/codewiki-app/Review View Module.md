---
tags: [core, codewiki-app, module]
---

# Review View Module

> The review page as the app's view draws and runs it.

## What it does

A proposal is a change to a note that the owner edited by hand. A sync makes one when the code under the note changed, and a coding agent makes one when it explains such a note. The text waits until the owner approves or rejects it. This module is the review page of the app: it draws the queue of waiting proposals and runs the decisions.

The queue is at the left, each row with a checkbox, the note, its kind and why it was made. A proposal that a reviewer agent held for the owner carries a Held chip. The open proposal is at the right, with the Approve and Reject buttons above it. While the mode is Approve everything, a red alert above them says new proposals are applied without review. A click on a row shows its proposal in place, with no history entry. After a decision the queue loads again quietly and the next proposal opens.

The status poll names what waits in every repository, and new proposals are told to the user (`take_proposal_counts`). What is selected, what opens next and what the user is told is worked out in [[Review Module]].

## Source

- `crates/codewiki-app/src/review_view.rs` — module `codewiki_app::review_view`

## How it works

Showing: `show_review` selects the first proposal alone and calls `show_proposal`. That sends a quiet GET for the proposal and remembers it as wanted. When the answer arrives, it is dropped if another proposal was asked for since, or the repository changed. With `Show::InPlace` it is also dropped if the user left the page.

Clicking: `click_review_row` updates the selection and opens the row in place when a click chose a new proposal. `review_clash` warns when a sync and an agent proposal for one note are both selected.

Retire proposals: `review_retire` lists the notes the proposal would delete, each with a check box. A ticked note is deleted; an unticked one is kept as history.

Deciding: `decide_review` takes the ids from `review_targets` and runs `decide` off the UI thread. `decide` uses the proposal's own route for one id and `Backend::decide_proposals` for several. A retire proposal always goes by its own route, which alone takes the notes to keep. When results return, notices are shown, pages of written notes are forgotten in every tab, and `after_decision` picks the next proposal or the empty page.

News: `take_proposal_counts` gets the status counts and, from a newer backend, the proposal ids. With ids it asks `review::arrivals`, so a proposal that replaced another also counts. With counts only, it asks `review::news`. Each repository with news gets a toast, and the total never exceeds what waits. `reload_stale_queue` then reloads the open repository's queue when it differs from the ids the status names. It stays out while the app is busy, and a page whose proposal is gone moves to the next one.

## Items

- `pub const QUEUE_WIDTH: f32` — width of the queue beside the open proposal.
- `const QUEUE_HEAD: f32` — the row above the queue, with the checkbox that selects every row: `ListSubheader.js`, `lineHeight: '48px'`.
- `const RETIRE_LIST_HEIGHT: f32` — how tall the list of a retire proposal's notes grows before it scrolls: the text of the proposal under it must stay in sight.
- `pub(crate) enum Show` — where the review page shows a proposal.
- `fn empty_review() -> Page` — the review page when nothing waits.
- `decide` — decide the proposals `ids` of the repository `repo`. One goes by its own route, which every backend has, and a refusal is its result; several go in one call, which an older backend refuses with an error that says so. Blocks; run it off the UI thread. `keep` names a retire proposal among them and the notes of it to keep: only its own route takes those, so it goes there by itself and the others as before; the results come back in the order of `ids`.

## Depends on

- [[Backend]] — uses `Backend`, `decide_proposals`
- [[codewiki-app]] — uses `Page`
- [[cw-client]] — uses `DecideResult`
- [[Live Module]] — uses `review_empty_page`

## Used by

- [[codewiki-app]] — from `decide_review`, `reload_stale_queue`, `review_queue`, `review_queue_width`

## Tested by

No test file reaches this code within three steps.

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
- [[codewiki-app]]
