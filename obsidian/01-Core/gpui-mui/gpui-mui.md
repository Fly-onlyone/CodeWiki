---
tags: [core, gpui-mui]
---

# gpui-mui

> Unofficial port of Material UI components and Motion springs to GPUI.

## What it does

`gpui-mui` is a library crate that draws Material UI components in GPUI, the native UI toolkit used by the desktop app. Each component follows the sizes, anatomy and behaviour of its Material UI 9.6.0 namesake, with the changes of the TradingAgent theme, and its springs are Motion 15.0.1's kind. Colors come from the active gpui-kit theme. It was moved out of the app into its own crate (version 0.1.0) and depends only on `gpui-kit`. The app re-exports it as `crate::mui` and `crate::contrast`, so app code did not change. It is an unofficial port, not affiliated with Material UI or Motion. Its README lists what is not ported, such as the focus ring theme option, density scaling, right-to-left layouts and typing a letter in a menu.

## Source

- `crates/gpui-mui/Cargo.toml` — package manifest
- `crates/gpui-mui/src/lib.rs` — crate root

## How it works

The crate root declares one module per component family and re-exports `Host`, `Assets` and `Glyph`. The crate knows nothing about the app. Everything the app used to give it by direct reference now goes through three small doors.

- [[Host Module]]: the host sets one `Host` global at start. It lends glass, borders, accent colors, name and logo. Without one, plain defaults apply.
- [[Scale Module]]: the host sets the zoom with `scale::set_scale`, and every size goes through `scale::px`.
- [[Icons Module (gpui-mui)]]: the host registers `Assets` as its asset source so the icons load.

Motion speed is set the same way: the host reads its own setting and passes it to `motion_scale::set`; the crate reads no environment variable itself. The app registers its `Host` right after `gpui_kit::init`.

## Items

Modules:

- [[Autocomplete Module]] — `Autocomplete`'s list: the choices that hang under a text field while it is typed in.
- [[Base Module]] — what every pressable control shares: MUI's `ButtonBase`.
- [[Button Module]] — `Button` and `IconButton`.
- [[Checkbox Module]] — `Checkbox`, at MUI's small size.
- [[Contrast Module]] — WCAG contrast arithmetic for translucent surfaces.
- [[Feedback Module]] — `Alert`, `Chip`, `LinearProgress` and the tooltip: how the host tells the user something.
- [[Host Module]] — what the host application lends the components.
- [[Icons Module (gpui-mui)]] — the icons the components draw, and the asset source that serves them.
- [[Interaction Module]] — how strongly a control answers the pointer: one set of numbers for hover, press and selection, read by every control in `mui`.
- [[List Module]] — `List`: rows that can be pressed, a heading over a group of them, and a folder that opens and closes.
- [[Menu Module]] — `Menu`: a short list of choices that opens beside the control that asked for it.
- [[Motion Module (mui)]] — how things move: springs, entrances and stagger.
- [[Motion Scale Module]] — the factor every motion is stretched by.
- [[Ripple Module]] — the ripple a control answers a press with.
- [[Scale Module]] — the size factor every component is drawn at: the host's zoom.
- [[Select Module]] — `Select`, in MUI's outlined variant and small size.
- [[Snackbar Module]] — `Snackbar`: a short message in the window's corner.
- [[Surfaces Module]] — `Paper`, `Card` and `Divider`: what content sits on, and `Typography`, how it is set.
- [[Switch Module]] — `Switch`.
- [[Tabs Module]] — `Tabs` and `Tab`.
- [[Text Field Module]] — `TextField`, in MUI's outlined variant and small size.
- [[Tokens Module]] — the numbers behind the components.

## Gotchas

- `gpui-kit` is pinned as `0.9.1` in a range (any 0.9.x) because a library should not pin exactly; the app pins the exact version.
- `publish = false`: the crate is used as a git dependency, with tags named `gpui-mui-<version>`.
- The `tokens` module is a table copied whole from MUI, so some entries have no user; dead-code warnings are allowed there.
- The crate forbids `unsafe` code.
- GPUI cannot scale an element, blur what is behind it, or space letters apart; components work around this, so they look close to MUI but not identical.
- Keys follow MUI 9.6.0: a row of tabs is one tab stop, and typing on a closed select chooses only when the host asks (`Select::typeahead`). A button inside a tab needs `IconButton::tab_stop(false)`, and tabs that can close or move need `Tab::key`.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
