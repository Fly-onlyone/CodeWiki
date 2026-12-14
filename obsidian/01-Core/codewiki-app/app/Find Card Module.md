---
tags: [core, codewiki-app, module]
---

# Find Card Module

> Module `codewiki_app::app::find_card` defining 14 items, including `FindCard`, `FIND_CARD_TOP`, and `FIND_ICON_BUTTON`.

## What it does

This file is find in note, opened with Ctrl+F. It owns the find bar: a small card that floats in the top right corner of a note page and holds a field, a match counter, previous and next buttons, and close. It also marks every match in the note, keeps the current one apart, and scrolls it into view.

## Source

- `crates/codewiki-app/src/app/find_card.rs` — module `codewiki_app::app::find_card`

## How it works

`open_find` opens the bar and puts the focus in the field. If one short line is selected in the note, it fills the field with that text. `refresh_find` runs the search when the note, the view, its text or the query changed. The same query on the same note keeps its place among the matches, so a diagram being drawn does not move you back to the first one. `mark_finds` paints the matches with range highlights and, when asked, reveals the current one. `find_step` moves to the next or previous match. `close_find` clears the marks and returns focus to the page. `sync_find` runs before each frame: it closes the bar on a page that is not a note and searches again when the view changed.

`space_for_find` gives the note's view room above its start, as tall as the bar, so the title is not stuck under the card.

`find_bar` draws the card. `find_card(room)` decides which parts fit: with room it keeps all of them, with less it gives up the two step buttons first, then the counter, and only then shrinks the field down to `FIND_FIELD_LEAST`.

## Items

- `pub(crate) const FIND_PREFILL: usize` — the longest text selected in the note that opens find in note with it.
- `pub(crate) const FIND_FIELD_WIDTH: f32` — the find bar's field, and the room its counter keeps, in design units.
- `pub(crate) const FIND_COUNTER_WIDTH: f32` — internal constant; used by `AppView::find_bar`, `FindCard::rest`.
- `pub(crate) const FIND_FIELD_MIN_WIDTH: f32` — how far the find field shrinks before the card gives up a part: its icon and a word of seven letters still fit (at 120 the seventh was cut).
- `pub(crate) const FIND_FIELD_LEAST: f32` — the least the find field shrinks to, with only close beside it: its icon and two or three letters.
- `pub(crate) const FIND_ICON_BUTTON: f32` — A small icon button of gpui-mui: its padding on both sides of the icon.
- `pub(crate) const FIND_CARD_FRAME: f32` — the find card's border and padding, left and right together.
- `pub(crate) const FIND_CARD_GAP: f32` — the gap between two parts of the find card.
- `pub(crate) struct FindCard` — what the find card holds beside its field and close, and how far its field shrinks, in the room it has.
- `pub(crate) fn find_card(room: f32) -> FindCard` — the find card for `room` design units between the margins of its page, so that it never reaches out of the page, over the pane beside it. With room to spare it holds every part and the field shrinks, down to `FIND_FIELD_MIN_WIDTH`. With less it gives up the two step buttons, whose keys still work, then the counter, which says where those keys are and when nothing is found, so it stays longer; then the field shrinks further, down to `FIND_FIELD_LEAST`.
- `pub(crate) const FIND_ELEVATION: usize` — the shadow of the find card, as the menus' (gpui-mui `surfaces::paper`).
- `pub(crate) const FIND_CARD_TOP: f32` — how far the find card is from the top of the page, and from its left edge when the pane is narrow.
- `pub(crate) const FIND_CARD_RIGHT: f32` — how far it is from the right edge: the page's scrollbar is 16 wide, and the card keeps 8 clear of it.
- `pub(crate) const FIND_REVEAL_INSET: f32` — how far below the top of the note a revealed match is kept: clear of the find card, which is its top gap, the field (the tallest part), its vertical padding and border, and 8 of air. The room above the note's start while find is open is as tall.

## Used by

- [[codewiki-app]] — from `find_bar`, `mark_finds`, `open_find`, `space_for_find`
- [[App Module]] — from `the_find_card_counts_its_icon_buttons_at_their_size`, `the_find_card_gives_up_parts_to_stay_in_its_page`

## Tested by

No test file reaches this code within three steps.

## Gotchas

- Enter and Shift+Enter still step through matches when the step buttons are gone, so the layout must never be the only way to reach them.
- A note over 4 KB is parsed off the UI thread. Until the parse lands the view has no text, so `refresh_find` waits instead of showing a false "No results".
- `FIND_REVEAL_INSET` must stay in step with the card's height, or a revealed match hides under the card.
- The card uses `occlude` so clicks on it do not reach the note.
- `FIND_FIELD_MIN_WIDTH` is 150 because at 120 the seventh letter of a word was cut.
- No test file reaches this code through the index, although tests of `find_card` sit in the app's own test file.

## See also

- [[_index]]
- [[codewiki-app]]
