---
tags: [core, codelore-app]
---

# Suggestions

> `Suggestions` is the state of one suggestion list: the hits in groups, whether the list is open, and which row the arrow keys point at.

## What it does

`Suggestions` is the state of one suggestion list: the hits in groups, whether the list is open, and which row the arrow keys point at. The app keeps two: one for the toolbar's search, and one for the list of notes that the sidebar's filter leaves. Home's search no longer uses it: Home filters its own Recent projects list in place. It holds no drawing code and does no lookup itself. The app fills it with `show` (backend hits) or `show_targets` (hits the app found in its own memory, as the sidebar filter does), and the [[Suggest Module]] explains the flow around it.

## Source

- `crates/codelore-app/src/suggest.rs` — definition of `Suggestions`

## How it works

Hits live in groups, each with a heading. A row is counted across all groups in order, so `target(index)` and the highlighted row agree with what is drawn.

`show` and `show_targets` store the trimmed query, replace the groups and clear the highlight. `show` first sorts raw JSON hits with `hit_groups` from the [[Live Module]], and opens the list only while the field has the focus; otherwise the hits are only kept for `reopen`. `show_targets` always opens it.

`highlighted` is `None` while the keys act on the field. `down` moves into the list and stops at the last row the list drew (`set_shown` tells `Suggestions` how many that was). It does nothing for an empty list. `up` moves back, and from the first row returns to the field. `typed` marks the field as focused and clears the highlight but leaves the old hits in view. `chosen` returns the highlighted hit, which Enter opens.

`close` hides the list but keeps hits and query, and drops the pending lookup in `task`. `blur` does the same and also notes that the field lost the focus. `clear` also forgets the hits. `reopen` shows the list again only if the field's trimmed text equals the stored query.

## Items

Declared as `pub struct Suggestions`.

Members:

- `pub fn show(&mut self, query: &str, hits: &Value)` — show the hits of `query`, with no row highlighted. While the field has not the focus they are only kept, for `Suggestions::reopen`.
- `pub fn show_targets(&mut self, query: &str, groups: Vec<(&'static str, Vec<HitTarget>)>)` — show `groups`, found for `query` in the app itself, with no row highlighted: the sidebar's filter of the notes.
- `pub fn close(&mut self)` — hide the list, keeping its hits for when the field has the focus again, and drop a lookup that has not answered.
- `pub fn blur(&mut self)` — the field lost the focus: hide the list and drop a lookup that has not answered, so that its answer opens nothing.
- `pub fn waiting(&self) -> bool` — whether a lookup waits for typing to pause, or runs.
- `pub fn clear(&mut self)` — forget the hits: the field is empty.
- `pub fn typed(&mut self)` — the text changed: the keys act on the field again until new hits come. The old ones stay in view meanwhile. Only a field with the focus is typed in.
- `pub fn reopen(&mut self, text: &str) -> bool` — the field has the focus: show the list again if its hits are those of `text`. Whether it is open now.
- `pub fn is_open(&self) -> bool` — public method, returns `bool`.
- `pub fn groups(&self) -> &[(&'static str, Vec<HitTarget>)]` — public method, returns `&[(&'static str, Vec<HitTarget>)]`; called by `Suggestions::show_targets`.
- `pub fn lead(&self) -> usize` — which of the groups holds the best hit.
- `pub fn highlighted(&self) -> Option<usize>` — public method, returns `Option<usize>`.
- `pub fn set_highlighted(&mut self, row: Option<usize>)` — highlight the row `row`, or none; a row past the last is none.
- `fn rows(&self) -> impl Iterator<Item = &HitTarget>` — the hits whose rows the list shows, in the order of the rows.
- `fn count(&self) -> usize` — the rows the keys can reach: those the list shows.
- `pub fn set_shown(&self, shown: Option<Vec<usize>>)` — the list drew `shown` rows of each group, or all of them with `None`.
- `pub fn target(&self, index: usize) -> Option<&HitTarget>` — the hit whose row is at `index`, counted across the groups.
- `pub fn chosen(&self) -> Option<&HitTarget>` — the highlighted hit, which Enter opens.
- `pub fn down(&mut self)` — down: into the list from the field, then on down it, stopping at the last row.
- `pub fn up(&mut self)` — up: back up the list, and from its first row back to the field.

## Depends on

- [[Live Module]] — uses `HitTarget`, `best_group`, `hit_groups`

## Used by

- [[codelore-app]] — from `AppView`, `choose_suggestion`, `suggest`, `suggestions_view`

## Tested by

11 tests inline in `crates/codelore-app/src/suggest.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app suggest::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests inside `crates/codelore-app/src/suggest.rs` exercise `Suggestions` directly, with hand-written hits and no window or backend. They hold:

- Rows are numbered across the groups in the order Notes, Symbols, Files, and `target` returns the right action for each row, and nothing past the last.
- The keys: with no row highlighted Enter has no chosen hit, Down enters the list and stops at the last row, Up goes back and from the first row returns to the field, and `typed` gives the keys back to the field. The keys stop at the last row the list drew.
- `show_targets` shows hits the app found itself, as the sidebar filter does: the list opens with no highlight, replaces earlier groups, and a row can be chosen. The list reopens for the same text.
- An empty list is open but `down` does nothing.
- Hits that come after `blur` open no list, and `reopen` brings it back for the same text. `reopen` works only for the text the hits were for, and not after `clear`, which also empties the groups.

The index also lists `crates/codelore-app/src/app/tests.rs`, but that file makes no check of `Suggestions`.

Not protected: `set_highlighted` is not called by a test, so the rule that a row past the last gives none is unchecked. The `task` field and its cancelling on `close` or `clear` are not tested, and nothing checks what the app does with `anchor`.

## Gotchas

- `task` is public: dropping a lookup cancels it, so a new lookup must replace the old one rather than sit beside it.
- `reopen` compares the trimmed text. After `clear` the query is empty, so it never reopens.
- Hits from `show` that arrive while the field has no focus open nothing. Only `typed` or `reopen` mark the field as focused again.
- An empty result list is still open. `down` then does nothing, so Enter falls back to the field's own action. `is_open` is also true then, so the list still takes Escape before the find card does.
- `set_shown` takes `&self` and uses a `Cell`, because the list reports its drawn rows while it is drawn. A stale value limits the keys until the next frame.
- `anchor` is where the field was drawn last frame. The list hangs under it, so it is wrong for one frame after a move.
- The sidebar filter sets the highlight itself with `set_highlighted`, so a sync that changes the notes keeps the keys on the same note. A row past the last gives none.
- Only the toolbar search and the sidebar's filter use this type. Home's search does not: it filters its own list.

## See also

- [[_index]]
- [[Suggest Module]]
