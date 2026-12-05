---
tags: [core, gpui-mui]
---

# Host

> The host's look, as plain values and functions.

## What it does

`Host` is the one value through which an application lends its look to the gpui-mui components: how opaque a card is, how a chrome color is tinted, the border color, a hairline along a card's top edge, two accent colors, and a name and logo for snackbar headers. Each field is a plain function or option with a default, so the crate works with no host at all.

## Source

- `crates/gpui-mui/src/host.rs` — definition of `Host`

## How it works

The app builds a `Host`, usually from `Host::DEFAULT` with some fields changed, and calls `set` once at start. In the app, `glass::lend` and `themes::lend` do this right after `gpui_kit::init`. Components such as cards, papers, list subheaders and snackbars call `Host::of(cx)` while drawing. `of` returns the global when there is one and `DEFAULT` otherwise. The fields take `&App`, so the answer can change from frame to frame.

## Items

Declared as `pub struct Host`.

Members:

- `pub const DEFAULT: Self` — the plain look: what the components draw with when no host is set.
- `pub fn of(cx: &App) -> &Self` — the host in effect.
- `pub fn set(self, cx: &mut App)` — make this the host for every component from now on.
- `fn default() -> Self` — public method, returns `Self`.

## Depends on

- [[Host Module]] — uses `DEFAULT`, `link`, `no_hairline`, `opaque`

## Used by

- [[Surfaces Module]] — from `card`, `card_fill`, `card_piece`, `paper`
- [[codewiki-app]] — from `main`
- [[Glass Module]] — from `lend`
- [[Themes Module]] — from `lend`
- [[Host Module]] — from `DEFAULT`
- [[List Module]] — from `subheader`
- [[Snackbar Module]] — from `snackbar`
- [[ListItemButton]] — from `render`

## Gotchas

- `set` replaces the whole global, so the later of two calls wins. The glass and theme parts of the app must build one value together, not set two.
- `Host::default()` is the same as `Host::DEFAULT`.
- The struct holds function pointers, not closures, so a field cannot capture state; it must read it from `App` or a global.

## See also

- [[_index]]
- [[Host Module]]
