---
tags: [core, codelore-app, module]
---

# Find Card Module

> Module `codelore_app::app::find_card` defining 18 items, including `FindCard`, `FIND_CARD_TOP`, and `FIND_ICON_BUTTON`.

## What it does

This file is find in note, opened with Ctrl+F. It owns the find bar: a small card that floats in the top right corner of a note page and holds a field, a match counter, previous and next buttons, and close. It also marks every match in the note, keeps the current one apart, and scrolls it into view.

## Source

- `crates/codelore-app/src/app/find_card.rs` — module `codelore_app::app::find_card`

## How it works

`open_find` does nothing under a palette, diagram viewer or menu, or on a page that is no note. With the bar closed, it opens it and puts the focus in the field. If one short line is selected in the note, it fills the field with that text. Otherwise the field keeps the last query and `open_find` selects it all, so typing replaces it, as in a browser. With the bar already open, a second Ctrl+F puts the focus back in the field and keeps the place among the matches.

`refresh_find` runs the search when the note, the view, its text or the query changed. The same query on the same note keeps its place among the matches, so a diagram being drawn does not move you back to the first one. `mark_finds` paints every match. The other matches get `other_find_wash`: the theme's yellow, translucent so it adds to the fill under it, which keeps a match in a quote visible. The current match gets `current_find_wash`: on a dark theme an orange blended from the theme's yellow and red, so it differs by hue and not only by strength; on a light theme gpui-mui's own stronger yellow. When asked, `mark_finds` also reveals the current match below `FIND_REVEAL_INSET`. `find_step` moves to the next or previous match. `close_find` clears the marks and returns focus to the page. `sync_find` runs before each frame: it closes the bar on a page that is not a note and searches again when the view changed.

`space_for_find` gives the note's view room above its start, as tall as the bar, so the title is not stuck under the card.

`find_bar` draws the card. `find_card(room)` decides which parts fit: first the step buttons go, then the counter, then the field shrinks to `FIND_FIELD_LEAST`.

## Items

- `const CURRENT_FIND_RED: f32` — how much of the theme's red is mixed into its yellow for the wash of the match find in note is at, on a dark theme: an orange, as browsers mark the current match among yellow ones.
- `const DARK_CURRENT_FIND: (f32, f32)` — the lightness and the strength of that orange on a dark theme, found with the contrast test on 2026-12-17: a link on it keeps 4.77:1 at the least (Gruvbox Dark), and it sits 0.22 from the other matches' wash at the least (Everforest Dark, Nord). The amber of gpui-mui's `found_current_tone` had the lightness of the other matches' wash and differed only in how strong its yellow was; a half-red orange laid at 0.90 was still read as one of the others in the guest's pictures.
- `pub(crate) fn other_find_wash(yellow: Hsla, look: &mui::interaction::Interaction) -> Hsla` — the wash behind the other matches of find in note: the theme's yellow at gpui-mui's found tone, laid translucent so that it adds to the fill under the match. On the page it gives gpui-mui's `found_wash`. Made opaque for the page, it took the color of a quote's fill, and a match in a quote did not show (VM test 2026-12-17).
- `current_find_wash` — the wash behind the match find in note is at, on the opaque surface `under`: on a dark theme an orange made of the theme's `yellow` and `red`, which stands apart from the yellow of the other matches by its hue; on a light theme gpui-mui's own, a stronger yellow, which stands apart enough there.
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

- [[codelore-app]] — from `find_bar`, `mark_finds`, `open_find`, `space_for_find`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The app's test file holds the layout of the find card. In a roomy page the card has the counter, the step buttons and a field at its usual least width. As the room shrinks, the step buttons go first, then the counter, and only then does the field get narrower, down to its own floor. The card never asks for more width than the page gives it, across a wide range of rooms. A second check keeps `FIND_ICON_BUTTON` equal to the size of a small icon button of gpui-mui, so a change in the library shows up as a failure and not as a card that overflows.

This file does not drive find itself. Opening and closing the bar, the text taken from a selection, searching again after a note is rebuilt, waiting for a long note to be parsed, stepping through matches, marking and revealing them, and the room made above the note have no check here. The wash colours are not checked here either.

## Gotchas

- Enter and Shift+Enter still step through matches when the step buttons are gone, so the layout must never be the only way to reach them.
- A note over 4 KB is parsed off the UI thread. Until the parse lands the view has no text, so `refresh_find` waits instead of showing a false "No results".
- `FIND_REVEAL_INSET` must stay in step with the card's height, or a revealed match hides under the card.
- The card uses `occlude` so clicks on it do not reach the note.
- `FIND_FIELD_MIN_WIDTH` is 150 because at 120 the seventh letter of a word was cut.
- The other matches' wash must stay translucent. Made opaque, it took the color of a quote's fill and a match in a quote did not show.
- `CURRENT_FIND_RED` and `DARK_CURRENT_FIND` were found with the contrast test in `crates/codelore-app/src/themes.rs`: a link on the orange keeps AA in every bundled dark theme, and the orange sits a set distance from the other matches' wash. Change them only with that test run.
- `current_find_wash` and `other_find_wash` are `pub(crate)` so that the themes tests can call them.
- Ctrl+F is bound to `FindInNote` in `crates/codelore-app/src/main.rs`, which also passes the field's own `Search` action on to `open_find`. Inside the note's editor, Ctrl+F opens the editor's own search, not this bar.

## See also

- [[_index]]
- [[codelore-app]]
