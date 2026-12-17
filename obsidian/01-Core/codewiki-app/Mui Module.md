---
tags: [core, codewiki-app, module]
---

# Mui Module

> The controls, drawn to Material UI's measurements: the `gpui-mui` crate, under the name the app has always used for them.

## What it does

This is the app's name for the `gpui-mui` crate (GPUI MUI), which holds the UI building blocks: buttons, switches, tabs, menus, text fields and so on. The app is native (GPUI, not a browser), so Material UI cannot be used directly. Each component copies the anatomy, sizes and behaviour of Material UI, with the app's own look where they differ, and its colors come from the active CodeWiki theme, so a theme change restyles every component.

The crate does not live in this workspace. It has its own repository (https://github.com/Fly-onlyone/gpui-mui) and is published on crates.io. `crates/codewiki-app/Cargo.toml` depends on version 0.3.1, which runs on Zed's published GPUI 0.3.0 together with `gpui-kit` 1.0.0. Version 0.3.1 added a vertical scrollbar to the Menu and Autocomplete lists, so a long list no longer stops on a whole row with nothing to say that it scrolls. This module re-exports the crate, so the app's screens still import from `crate::mui`. The crate takes its springs and entrances from the published GPUI Kinetic crate (0.2.1), so the app's `mui::motion` reaches those too.

## Source

- `crates/codewiki-app/src/mui.rs` — module `codewiki_app::mui`

## How it works

The file is one line of code, `pub use gpui_mui::*`, plus the tests that need the app's bundled themes. There is no logic here. Screens such as settings and the report pages import the pieces they need from the crate's submodules through `crate::mui`.

The crate cannot know the app, so the app lends it things at start. `main` sets the motion speed first, before anything of GPUI: `mui::motion::speed::set`, fed by `mui::motion::parse_scale` from `CODEWIKI_MOTION_SCALE`. Then `init_app`, inside the run loop, builds a `Host` with the app's name and logo, lets `glass::lend` and `themes::lend` add the app's glass and brand colors, and registers it with `Host::set`. The zoom factor reaches the crate through the app's zoom module. Without a `Host`, the crate draws plain defaults. The one test kept here walks the app's bundled dark themes and checks that the lifted suggestion list keeps its text readable.

## Tested by

1 test inline in `crates/codewiki-app/src/mui.rs`.

```sh
cargo test -p codewiki-app mui::
```

## What the tests protect

The module holds a unit test, inside `crates/codewiki-app/src/mui.rs`. It needs the app's bundled themes, which the `gpui-mui` crate cannot see, so it lives here and not in the crate.

The test holds this promise: in every bundled dark theme, the lifted surface of the suggestion list keeps the list's two text colors readable. It reads each theme's popover and muted colors, asks the crate's `autocomplete::lift` for the share of white to mix in, and checks that the contrast stays at the AA level. It also checks that at least eight dark themes were found, so an emptied theme list does not pass, and that the lift is at least 0.04 in every theme, so the list still stands out from the plain surface.

What they leave unprotected: everything else the crate draws. The crate's own tests, in its repository, cover its components. Nothing here checks light themes, user themes, or the colors of other controls, and nothing checks the `Host` that `main` lends to the crate. The re-export `pub use gpui_mui::*` has no test of its own: it is checked by the build. A new crate version that changes `lift` can fail this test, and the cause is then outside this repository.

## Gotchas

- Components are not edited here. A change is made in the `gpui-mui` repository, released there, and taken by raising the version in `crates/codewiki-app/Cargo.toml` (now `gpui-mui` 0.3.1, next to `gpui-kit` pinned to exactly 1.0.0). The lock file pins the version the app builds with, and a weekly check (see [[From Push to Release]]) opens an issue when crates.io has a newer one.
- GPUI cannot scale an element, blur what is behind it, or space letters apart. Components that look different from Material UI there are working around these limits, not making mistakes.
- Order at start: `main` sets the motion speed, then inside the run loop `init_app` calls `gpui_kit::init(cx)` and `Host::set`, before the window opens. A control drawn before `Host::set` runs gets the plain defaults.
- Since version 0.2 the motion scale is `motion::speed::set` with `motion::parse_scale`, and `Enter::dialog()` and `Enter::toast()` are functions.
- Some behaviour is opt-in or differs from a plain port: `IconButton::tab_stop(false)` takes a button out of the Tab order, `Select::typeahead` lets typing on a closed select choose, and tabs keep one tab stop with arrow keys moving between them. The app's own tab bar (`tab_bar` in `crates/codewiki-app/src/app/tabs.rs`) uses the first for its close buttons and gives each tab a stable `key`, so focus and hover stay on a tab while others close.
- The re-export is the whole crate (`pub use gpui_mui::*`), so `crate::mui` names change only when the crate's do.

## See also

- [[_index]]
- [[codewiki-app]]
