---
tags: [core, codelore-app, module]
---

# Suggest Module

> What the search field suggests while it is typed in: the hits of its text, looked up at each pause in typing, in a list under the field.

## What it does

The search box in the app's toolbar shows a list of hits under itself while you type, so you see results without pressing Enter. The sidebar's filter of the notes shows a list too, of the notes it leaves. This module keeps the state of those lists: the hits it shows, whether it is open, which row the arrow keys point at, and the lookup that waits for you to stop typing. The app's main view in [[codelore-app]] owns two [[Suggestions]] values, one for each box, and changes them from the boxes' events. The autocomplete control of the published `gpui-mui` crate (reached as `crate::mui`) draws the list.

Home's search is not one of them: it filters the Recent projects list of its own page in place.

The box keeps the keyboard the whole time. Down moves from the box into the list and on down it; Up moves back up and, from the first row, back to the box. Enter opens the highlighted hit. With no row highlighted, Enter in the toolbar box opens the full Search page.

## Source

- `crates/codelore-app/src/suggest.rs` — module `codelore_app::suggest`

## How it works

The picture shows the path from a key to the list. `AppView::suggest` in [[codelore-app]] starts it on every change of the text. An empty text calls `clear` instead, and the list goes away. Any text does the same while an update is being installed, because the update stops the backend.

The lookup asks `GET /v1/repos/{id}/search` with `mode=text` and `limit` set to `LIMIT`. Text mode matches the start of each word and never calls the embedder, so asking at every pause stays cheap. `show` hands the hits to `hit_groups` in [[Live Module]], which sorts them into Notes, Symbols and Files. A kind with no hit gets no group.

`fit` decides how many hits of each group the list shows: only whole rows that fit in 40 percent of the window, a group's heading only with its first row, and each group gets its first row before any gets a second. The list reports what it drew through `set_shown`, and the keys never move onto a row nobody sees.

The root view catches Up, Down and Escape while the list is open and calls `up`, `down` or `close`. Enter calls `chosen`: a highlighted hit is opened with the action that `hit_target` gave it; otherwise the full search runs. A click on a row calls `AppView::choose_suggestion`, and `target` turns the row number into a hit.

`close` hides the list but keeps its hits, and drops a lookup that has not answered. Escape, Enter, a chosen row and `blur` all close it. `blur` also notes that the field lost the focus, so hits that arrive later are kept with the list closed. `typed` and `reopen` mark the field as focused again, and `reopen` shows the list only if the box still holds the text the hits were for.

## Items

- `pub const PAUSE: Duration` — how long typing must pause before the field's text is looked up.
- `pub const LIMIT: usize` — how many hits the list shows.
- `const HEIGHT_SHARE: f32` — `autocomplete.rs`, `HEIGHT_SHARE`: the list's most height, of the window's.
- `const LIST_PADDING: f32` — `autocomplete.rs`, `LIST_PADDING`: the space above and below the rows.
- `const SUBHEADER_HEIGHT: f32` — `list.rs`, `SUBHEADER_HEIGHT`: a group's heading.
- `const TWO_LINE_HEIGHT: f32` — `list.rs`, `TWO_LINE_HEIGHT`: a row with a quieter line under its label.
- `const LEAD_ROWS: usize` — how many rows the group of the best hit gets before the others share.
- `fn row_height(hit: &HitTarget) -> f32` — private function, returns `f32`; called by `fit`.
- `fit` — how many hits of each of `groups` the list shows when the window is `window_height` high: only whole rows, and a group's heading only with its first row. The group `lead`, which holds the best hit, gets up to `LEAD_ROWS` rows first, as long as one row of another group still fits after them: with one row for each group a question showed a single note, and the right one was the second. The rest is dealt out in turns, as the search deals its places, so that a long group of notes does not push the symbols out of the list. Always at least the first row of the first group that has one, even in a window too low for it.
- [[Suggestions]] — struct

## Depends on

- [[Live Module]] — uses `HitTarget`

## Used by

- [[codelore-app]] — from `suggest`, `suggestions_view`

## Tested by

11 tests inline in `crates/codelore-app/src/suggest.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app suggest::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests inside `crates/codelore-app/src/suggest.rs` drive `Suggestions` and `fit` with hand-written hits and measures, with no window and no backend. They hold:

- Rows are counted across the groups in the order Notes, Symbols, Files, and the row number maps to the right action. A row past the last gives nothing. The drawn list and Enter must share this count.
- The keys: with nothing highlighted Enter has no chosen hit, so it searches the field's text. Down enters the list and stops at the last row, Up goes back and from the first row returns to the field, and typing gives the keys back to the field. The keys also stop at the last row the list drew.
- Targets found in the app, as for the sidebar filter, show like hits, start with no row highlighted, and can be chosen.
- `fit` shows only whole rows, never ends the list on a bare heading, deals rows out to the groups in turns, and keeps at least the first row in a window too low.
- Hits that come after the field lost the focus open no list, and `reopen` brings it back for the same text.
- The list comes back only for the text it was for, and `clear` forgets the hits.

The index also lists `crates/codelore-app/src/app/tests.rs`, but that file makes no check of the suggestion list. It covers other rules of the app's view and window.

Not protected: the pause before a lookup, the limit of hits, and the backend request, which live in `AppView` and the search route. Dropping a waiting lookup on `close` is not checked. The update guard, the Escape handling in the root view, `choose_suggestion`, and the drawing of the list are also untested.

## Gotchas

- Rows are counted across the groups, in the order Notes, Symbols, Files. The drawn list and `target` must count the same way, or Enter opens a different hit from the highlighted one.
- The measures in `fit` copy those of the list control in `gpui-mui` (height share, padding, heading and row heights). If the control changes them, the list shows a cut row.
- After the text changes, the old hits stay in view until new ones come (`typed`), but no row is highlighted. Enter in that moment runs the full search of the new text.
- Hits that arrive while the field has no focus open nothing. A list that opened after the focus left once stayed over the page.
- The lookup does not go through `AppView::run`. It shows no busy line and no error banner: a failed lookup only closes the list.
- A backend older than this module does not know `mode=text` and ignores it. It answers with the full search, which asks the embedder each time.
- The sidebar filter's list is filled by `show_targets` from the notes in memory, so it has no pause and no lookup.
- An open list keeps its own Escape. While `is_open` is true, Escape closes the list and the find card stays open; a second Escape then reaches the find card.

## See also

- [[_index]]
- [[codelore-app]]
