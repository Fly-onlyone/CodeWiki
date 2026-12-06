---
tags: [core, codewiki-app, module]
---

# Suggest Module

> What the search field suggests while it is typed in: the hits of its text, looked up at each pause in typing, in a list under the field.

## What it does

The search box in the app's toolbar shows a list of hits under itself while you type, so you see results without pressing Enter. The sidebar's filter of the notes shows a list too, of the notes it leaves. This module keeps the state of those lists: the hits it shows, whether it is open, which row the arrow keys point at, and the lookup that waits for you to stop typing. The app's main view in [[codewiki-app]] owns two [[Suggestions]] values, one for each box, and changes them from the boxes' events. The autocomplete control of the published `gpui-mui` crate (reached as `crate::mui`) draws the list.

Home's search is not one of them: it filters the Recent projects list of its own page in place.

The box keeps the keyboard the whole time. Down moves from the box into the list and on down it; Up moves back up and, from the first row, back to the box. Enter opens the highlighted hit. With no row highlighted, Enter in the toolbar box opens the full Search page.

## Source

- `crates/codewiki-app/src/suggest.rs` — module `codewiki_app::suggest`

## How it works

The picture shows the path from a key to the list. `AppView::suggest` in [[codewiki-app]] starts it on every change of the text. An empty text calls `clear` instead, and the list goes away. Any text does the same while an update is being installed, because the update stops the backend.

The lookup asks `GET /v1/repos/{id}/search` with `mode=text` and `limit` set to `LIMIT`. Text mode matches the start of each word and never calls the embedder, so asking at every pause stays cheap. `show` hands the hits to `hit_groups` in [[Live Module]], which sorts them into Notes, Symbols and Files. A kind with no hit gets no group.

The root view catches Up, Down and Escape while the list is open, before the search box can use them, and calls `up`, `down` or `close`. The command palette takes these keys first while it is open, and the list is not drawn then. Enter calls `chosen`: a highlighted hit is opened with the action that `hit_target` gave it; otherwise the full search runs. A click on a row calls `AppView::choose_suggestion` with the row's number, and `target` turns that number into a hit.

`close` hides the list but keeps its hits, and drops a lookup that has not answered. Escape, Enter, a chosen row and the box losing the focus all close it. When the box gets the focus back, or is clicked, `reopen` shows the list again, but only if the box still holds the text the hits were for.

## Items

- `pub const PAUSE: Duration` — how long typing must pause before the field's text is looked up.
- `pub const LIMIT: usize` — how many hits the list shows.
- [[Suggestions]] — struct

## Used by

- [[codewiki-app]] — from `suggest`

## Gotchas

- Rows are counted across the groups, in the order Notes, Symbols, Files. The drawn list and `target` must count the same way, or Enter opens a different hit from the highlighted one.
- After the text changes, the old hits stay in view until new ones come (`typed`), but no row is highlighted. Enter in that moment runs the full search of the new text.
- The lookup does not go through `AppView::run`. It shows no busy line and no error banner: a failed lookup only closes the list.
- A backend older than this module does not know `mode=text` and ignores it. It answers with the full search, which asks the embedder each time.
- The sidebar filter's list is filled by `show_targets` from the notes in memory, so it has no pause and no lookup.
- An open list keeps its own Escape. While `is_open` is true, Escape closes the list and the find card stays open; a second Escape then reaches the find card.

## See also

- [[_index]]
- [[codewiki-app]]
