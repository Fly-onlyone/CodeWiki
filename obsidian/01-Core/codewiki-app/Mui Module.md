---
tags: [core, codewiki-app, module]
---

# Mui Module

> The controls, drawn to Material UI's measurements: the `gpui-mui` crate, under the name the app has always used for them.

## What it does

This is the app's name for the [[gpui-mui]] crate, which holds the UI building blocks: buttons, switches, tabs, menus, text fields and so on. The app is native (GPUI, not a browser), so Material UI cannot be used directly. Each component copies the anatomy, sizes and behaviour of Material UI 9.6.0 (the crate's README names the version, and Motion 15.0.1 for the springs), plus the changes the TradingAgent theme makes. Colors come from the active CodeWiki theme, so a theme change restyles every component. The port moved out of the app into its own crate, and the app keeps the old path `crate::mui` so its screens did not change. The crate's README has a "Not ported" section that lists what MUI ships and the crate leaves out.

## Source

- `crates/codewiki-app/src/mui.rs` — module `codewiki_app::mui`

## How it works

The file is one line of code, `pub use gpui_mui::*`, plus the tests that need the app's bundled themes. There is no logic here. Screens such as settings and the report pages import the pieces they need from the submodules through `crate::mui`. [[Tokens Module]] holds the MUI measurement table; [[Motion Module (mui)]] and [[Ripple Module]] hold the animation parts.

The crate cannot know the app, so the app lends it things at start, in `main`: a `Host` with the app's glass, brand colors, name and logo (set by `glass::lend` and `themes::lend`), the zoom factor, and the motion factor read from `CODEWIKI_MOTION_SCALE`. Without a `Host`, the crate draws plain defaults. The one test kept here walks the app's bundled dark themes and checks that the lifted suggestion list keeps its text readable.

## Gotchas

- Edit components in `crates/gpui-mui/src/`, not here. This file holds no components.
- GPUI cannot scale an element, blur what is behind it, or space letters apart. Components that look different from MUI there are working around these limits, not making mistakes.
- The tokens module is marked to allow dead code. It is a table copied whole from MUI, so unused entries are normal. Do not delete them to silence a warning.
- The motion scale has a module of its own, apart from the motion module, so that the code that sets the scale does not have to depend on the code that animates.
- Order at start: `gpui_kit::init(cx)` first, before a window opens, then the crate's three steps (assets, scale, `Host`). A control drawn before `Host::set` runs gets the plain defaults, so `main` sets it early.
- Some behaviour is opt-in or differs from a plain port: `IconButton::tab_stop(false)` takes a button out of the Tab order, `Select::typeahead` lets typing on a closed select choose, and tabs keep one tab stop with arrow keys moving between them (`Tab::key` names a tab for that).

## See also

- [[_index]]
- [[codewiki-app]]
