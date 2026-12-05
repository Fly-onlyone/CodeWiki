---
tags: [core, gpui-mui, module]
---

# Host Module

> What the host application lends the components.

## What it does

The components draw from the active gpui-kit theme. A host application that draws its surfaces in its own way (translucent glass, tinted borders, brand colors) tells them so through one [[Host]] value, set once at start with `Host::set`. Without one, every field has a plain default: opaque surfaces, the theme's own border, no accent line, and the theme's own colors. This keeps the crate free of any app code.

## Source

- `crates/gpui-mui/src/host.rs` — module `gpui_mui::host`

## How it works

`Host` is a GPUI global holding function pointers and two optional strings. `Host::set` stores it with `set_global`. Components call `Host::of(cx)`, which returns the global if one is set and otherwise the static `DEFAULT`. The defaults are small private functions: `opaque` returns 1, `untinted` returns the color unchanged, `theme_border` reads the theme's border, `no_hairline` returns an empty `div`, and `link` and `primary` return those theme colors for the secondary and tertiary accents. The functions take `&App`, so a host can answer differently per frame, for example a pane opacity that follows the window state.

## Items

- [[Host]] — the host's look, as plain values and functions.
- `static DEFAULT: Host` — used when no `Host` is set.
- `fn opaque(_: &App) -> f32` — private function, returns `f32`; called by `DEFAULT`.
- `fn untinted(color: Hsla, _: &App) -> Hsla` — private function, returns `Hsla`; called by `DEFAULT`.
- `fn theme_border(cx: &App) -> Hsla` — private function, returns `Hsla`; called by `DEFAULT`.
- `fn no_hairline(_: &App) -> Div` — private function, returns `Div`; called by `DEFAULT`.
- `fn link(theme: &Theme) -> Hsla` — private function, returns `Hsla`; called by `DEFAULT`.
- `fn primary(theme: &Theme) -> Hsla` — private function, returns `Hsla`; called by `DEFAULT`.

## Depends on

- [[Host]] — uses `DEFAULT`, `Host`

## Used by

- [[Host]] — from `DEFAULT`, `of`

## Gotchas

- Set the `Host` once, before the first draw; components read it on every render and nothing caches it.
- A new `Host` replaces the old one whole. Start from `Host::DEFAULT` and change only the fields you need.
- `name` and `logo` default to none, so a snackbar header shows nothing until the host sets them. `logo` is a path the host's own asset source must serve.

## See also

- [[_index]]
- [[gpui-mui]]
