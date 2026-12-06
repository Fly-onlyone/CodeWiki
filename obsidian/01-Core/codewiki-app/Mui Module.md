---
tags: [core, codewiki-app, module]
---

# Mui Module

> The controls, drawn to Material UI's measurements: the `gpui-mui` crate, under the name the app has always used for them.

## What it does

This is the app's name for the `gpui-mui` crate, which holds the UI building blocks: buttons, switches, tabs, menus, text fields and so on. The app is native (GPUI, not a browser), so Material UI cannot be used directly. Each component copies the anatomy, sizes and behaviour of Material UI, with the app's own look and values where they differ, and its colors come from the active CodeWiki theme, so a theme change restyles every component.

The crate no longer lives in this workspace. It has its own repository (https://github.com/Fly-onlyone/gpui-mui) and is published on crates.io as version 0.1.0. `crates/codewiki-app/Cargo.toml` depends on that published version, and this module re-exports it, so the app's screens still import from `crate::mui`. The crate's own README, in its repository, lists what it ports and what it leaves out.

## Source

- `crates/codewiki-app/src/mui.rs` — module `codewiki_app::mui`

## How it works

The file is one line of code, `pub use gpui_mui::*`, plus the tests that need the app's bundled themes. There is no logic here. Screens such as settings and the report pages import the pieces they need from the crate's submodules through `crate::mui`.

The crate cannot know the app, so the app lends it things at start, in `main`: a `Host` with the app's glass, brand colors, name and logo (set by `glass::lend` and `themes::lend`), the zoom factor, and the motion factor read from `CODEWIKI_MOTION_SCALE`. Without a `Host`, the crate draws plain defaults. The one test kept here walks the app's bundled dark themes and checks that the lifted suggestion list keeps its text readable.

## Gotchas

- Components are not edited here. A change is made in the `gpui-mui` repository, released there, and taken by raising the version in `crates/codewiki-app/Cargo.toml`. The lock file pins the version the app builds with.
- GPUI cannot scale an element, blur what is behind it, or space letters apart. Components that look different from Material UI there are working around these limits, not making mistakes.
- Order at start: `gpui_kit::init(cx)` first, before a window opens, then the crate's three steps (assets, scale, `Host`). A control drawn before `Host::set` runs gets the plain defaults, so `main` sets it early.
- Some behaviour is opt-in or differs from a plain port: `IconButton::tab_stop(false)` takes a button out of the Tab order, `Select::typeahead` lets typing on a closed select choose, and tabs keep one tab stop with arrow keys moving between them (`Tab::key` names a tab for that).

## See also

- [[_index]]
- [[codewiki-app]]
