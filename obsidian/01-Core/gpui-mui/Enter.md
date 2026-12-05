---
tags: [core, gpui-mui]
---

# Enter

> An entrance: where the element comes from, on which spring, after what wait.

## What it does

`Enter` describes how an element arrives on screen: the offset it starts from, the spring that moves it, and a delay before it starts. It ports the entrances of TradingAgent's Framer Motion code (page, card cascade, list stagger) without the scale, which GPUI cannot do. Presets exist for pages, dialogs, menus and toasts. Use it with [[EnterExt]].

## Source

- `crates/gpui-mui/src/motion.rs` — definition of `Enter`

## How it works

`rise` starts the element below its place and `slide` starts it to the left. `card(index)` and `row(index)` add a delay of `stagger_delay`: 80 ms per card or 30 ms per row, stopping at index 12 so a long list does not arrive seconds late. `at(progress)` returns the x and y offset and the opacity at a point of the animation. The offset is the start offset times the part still to go, so it follows a spring that overshoots, while the opacity is clamped to 0..1.

## Items

Declared as `pub struct Enter`.

Members:

- `pub const PAGE: Self` — `pageEntrance`.
- `pub const DIALOG: Self` — `scaleIn`, without the scale: a short drop on the bouncy spring.
- `pub const MENU: Self` — A menu under its button. MUI grows a menu out of its anchor (`Grow/Grow.js`), which is a scale; this is the drop that is left.
- `pub const TOAST: Self` — A toast in the window's corner. MUI grows a Snackbar in (`Grow/Grow.js`), which is a scale; this is the short rise that is left.
- `pub const fn rise(distance: f32, spring: Spring) -> Self` — comes up from `distance` pixels below.
- `pub const fn slide(distance: f32, spring: Spring) -> Self` — comes in from `distance` pixels to the left.
- `pub fn card(index: usize) -> Self` — item `index` of a `staggerCascade`.
- `pub fn row(index: usize) -> Self` — item `index` of a `listStagger`.
- `pub const fn after(mut self, delay: Duration) -> Self` — public method, returns `Self`; called by `Enter::card`, `Enter::row`.
- `pub fn at(self, progress: f32) -> (f32, f32, f32)` — where the element is and how visible, `progress` of the way in. `progress` may pass 1 while the spring overshoots; the offset follows it and the opacity does not.

## Depends on

- [[Motion Module (mui)]] — uses `BOUNCY`, `CARD_RISE`, `CARD_STAGGER`, `PAGE`
- [[Spring]] — uses `Spring`

## Used by

- [[codewiki-app]] — from `diagram_viewer_view`, `page_content`, `palette_view`, `toasts_view`
- [[Doc View Module]] — from `column`, `draw_strip`, `render`, `table_row`
- [[Autocomplete Module]] — from `render`
- [[Menu]] — from `render`
- [[EnterExt]] — from `enter`

## Gotchas

- `DIALOG`, `MENU` and `TOAST` use a negative or short rise because MUI's grow-in scale is missing; they only move and fade.
- `after` replaces the delay; it does not add to it.
- Progress above 1 moves the element past its place (the bounce), but it never becomes more than fully visible.
- Delays and springs are stretched by the host's motion scale.

## See also

- [[_index]]
- [[Motion Module (mui)]]
