---
tags: [core, gpui-mui, module]
---

# Duration Module

> How long a transition takes.

## What it does

These are MUI's seven standard transition times (Material UI 9.6.0; no number changed from earlier versions), copied from its transitions file. Components of the `gpui-mui` crate use a name such as `SHORTEST` instead of a raw number, so all controls animate at the same pace and the app matches MUI's feel.

## Source

- `crates/gpui-mui/src/tokens.rs` — module `gpui_mui::tokens::duration`

## How it works

Each constant is a `Duration`. A component builds a transition from one of them and an easing curve from [[Curve Module]]. The values are 150, 200, 250, 300 and 375 ms for `SHORTEST`, `SHORTER`, `SHORT`, `STANDARD` and `COMPLEX`. `ENTERING_SCREEN` is 225 ms and `LEAVING_SCREEN` is 195 ms, for the drawer.

Small state changes use the short ones: checkbox, switch, icon buttons and list rows use `SHORTEST`; text fields, selects and table rows use `SHORTER`. A folder opening in a list uses `STANDARD`.

## Items

- `pub const SHORTEST: Duration` — 150 ms, for small changes such as a switch or a hover tint.
- `pub const SHORTER: Duration` — 200 ms.
- `pub const SHORT: Duration` — 250 ms.
- `pub const STANDARD: Duration` — 300 ms.
- `pub const COMPLEX: Duration` — 375 ms, the longest.
- `pub const ENTERING_SCREEN: Duration` — 225 ms, for something that enters the screen.
- `pub const LEAVING_SCREEN: Duration` — 195 ms, for something that leaves the screen.

## Used by

- [[Motion Module (mui)]] — from `drawer`, `glide`
- [[Doc View Module]] — from `table_row`
- [[Checkbox Module]] — from `render`
- [[List Module]] — from `render`
- [[Switch Module]] — from `render`
- [[Tabs Module]] — from `render`
- [[Text Field Module]] — from `render`
- [[IconButton]] — from `render`

## Gotchas

- Wrap a duration in `motion::scaled` before use. The scale is the factor the host set, and a raw constant ignores it.
- Leaving is faster than entering, on purpose: 195 against 225 ms. MUI does the same.
- `SHORT` and `COMPLEX` may have no user in the app. Check before you rely on them.

## See also

- [[_index]]
- [[gpui-mui]]
