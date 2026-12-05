---
tags: [core, gpui-mui, module]
---

# Curve Module

> The control points of MUI's easing curves.

## What it does

These are the four easing curves of Material UI (9.6.0; no number changed from earlier versions), copied from its transitions file. An easing curve says how fast an animation moves at each moment: slow start, slow end, or both. Each curve is four numbers, the control points of a cubic Bezier. Components of the `gpui-mui` crate pick one by name so that every control moves in the same way.

## Source

- `crates/gpui-mui/src/tokens.rs` — module `gpui_mui::tokens::curve`

## How it works

Pass a curve to `tokens::easing`. It returns a function that maps the share of time passed (0 to 1) to the share of the change done (0 to 1). A transition then uses that function.

- `EASE_IN_OUT` starts and ends slowly. It is MUI's default. Checkbox, switch, buttons and list rows use it for color and position changes.
- `EASE_OUT` starts fast and ends slowly, for something that enters the screen. Text fields, selects and the drawer's open step use it.
- `EASE_IN` starts slowly and ends fast, for something that leaves.
- `SHARP` is a quick curve for something that may return, such as the drawer closing.

## Items

- `pub const EASE_IN_OUT: [f32; 4]` — `easeInOut`: speeds up, then slows down. MUI's default curve.
- `pub const EASE_OUT: [f32; 4]` — `easeOut`: starts fast and slows down, for something that enters the screen.
- `pub const EASE_IN: [f32; 4]` — `easeIn`: starts slow and speeds up, for something that leaves the screen.
- `pub const SHARP: [f32; 4]` — `sharp`: for something that may return to the screen at any moment.

## Used by

- [[Motion Module (mui)]] — from `drawer`, `glide`
- [[Doc View Module]] — from `table_row`
- [[Base Module]] — from `new`
- [[Button Module]] — from `ease`
- [[Checkbox Module]] — from `render`
- [[List Module]] — from `render`
- [[Ripple Module]] — from `frame`
- [[Switch Module]] — from `render`

## Gotchas

- Pair a curve with a duration from [[Duration Module]] and pass the time through `motion::scaled`, so the host's motion factor is respected.
- The values are MUI's. Changing one changes every control that uses it. A test checks that every curve starts at 0 and ends at 1, and that ease-out is ahead of ease-in at the half way point.
- `EASE_IN` may have no user in the app. Check before you rely on it.

## See also

- [[_index]]
- [[gpui-mui]]
