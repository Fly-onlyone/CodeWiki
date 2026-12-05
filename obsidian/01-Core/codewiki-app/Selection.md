---
tags: [core, codewiki-app]
---

# Selection

> Which proposals of the queue are selected, by id.

## What it does

`Selection` remembers which proposals in the review queue are ticked, by id. It makes the queue behave like a file list: a plain click opens one row, Ctrl adds or removes a row, Shift selects a range, and the checkbox above the queue selects all or none. Bulk actions such as approve or dismiss act on the ids it holds.

## Source

- `crates/codewiki-app/src/review.rs` — definition of `Selection`

## How it works

The queue's order is passed into each call; the selection stores only a set of ids and an anchor, the row a range starts from (the last one clicked).

`click` takes the queue order, the clicked id and a `Click` kind. `Click::with_keys` picks the kind from the held keys, and Shift wins over Ctrl. A plain click replaces the selection with that row, sets the anchor, and returns the id so the caller opens it. Toggle (Ctrl) calls `toggle`, which flips the id and makes it the anchor. Range selects every row between the anchor and the clicked row in queue order, and keeps the anchor, so a second range replaces the first. With no anchor, a range selects just the row. A click on an id not in the queue does nothing.

`toggle_all` asks `header`: when every row is selected it calls `clear`, otherwise `select_all`. `header` gives the state of the master checkbox: unchecked, checked or indeterminate. `in_order` returns the selected ids in queue order. `retain` drops ids that are no longer pending, and the anchor too if its row is gone.

## Items

Declared as `pub struct Selection`.

Members:

- `pub fn click(&mut self, order: &[String], id: &str, how: Click) -> Option<String>` — change the selection as a click on the row `id` of the queue `order` does. Returns the proposal to open: a plain click opens its row.
- `pub fn toggle(&mut self, id: &str)` — add `id` to the selection, or take it out: its checkbox, or a click with Ctrl.
- `pub fn select_all(&mut self, order: &[String])` — public method; called by `Selection::toggle_all`.
- `pub fn clear(&mut self)` — public method; called by `Selection::toggle_all`.
- `pub fn toggle_all(&mut self, order: &[String])` — the checkbox above the queue: everything selected clears the selection, anything else selects every row.
- `pub fn retain(&mut self, pending: &[String])` — drop the ids that are no longer pending.
- `pub fn contains(&self, id: &str) -> bool` — public method, returns `bool`; called by `Selection::header`, `Selection::in_order`, `Selection::retain`.
- `pub fn len(&self) -> usize` — public method, returns `usize`; called by `Selection::header`.
- `pub fn in_order(&self, order: &[String]) -> Vec<String>` — the selected ids, in the order of the queue.
- `pub fn header(&self, order: &[String]) -> Check` — what the checkbox above the queue shows: every row selected, none, or some.

## Depends on

- [[Review Module]] — uses `Click`, `pending`
- [[Checkbox Module]] — uses `Check`

## Used by

- [[codewiki-app]] — from `click_review_row`, `open_find`, `palette_matches`, `review_queue`
- [[Review Module]] — from `State`, `clash_warning`, `forget_written`, `targets`
- [[Toasts]] — from `offer`, `push`, `sent`
- [[Startup Module]] — from `touched`

## Gotchas

- Only a plain click returns a proposal to open; Ctrl and Shift clicks return nothing, so they never change the open proposal.
- Call `retain` after the queue changes (a decision or a refresh), or the selection may keep ids of proposals that are gone and act on them.
- `select_all` does not move the anchor, while `clear` resets it.
- The set is kept sorted by id, not by queue order. Use `in_order` when the order matters.

## See also

- [[_index]]
- [[Review Module]]
