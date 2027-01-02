---
tags: [integration]
---

# gpui_mui

> `gpui-mui` is an unofficial port of Material UI components to GPUI: buttons, checkboxes, tabs, menus, selects, autocomplete, snackbars, icons and motion helpers, drawn to Material UI's measurements on top of `gpui_kit`.

## What it does

`gpui-mui` is an unofficial port of Material UI components to GPUI: buttons, checkboxes, tabs, menus, selects, autocomplete, snackbars, icons and motion helpers, drawn to Material UI's measurements on top of `gpui_kit`. Its springs and entrance animations come from a second published crate, `gpui-kinetic` (0.2.1 in the lock file), which `gpui-mui` 0.3 depends on. The app does not name `gpui-kinetic` in its manifest. The crate lives in its own repository and is published on crates.io. `codelore-app` depends on version 0.3.1, which the lock file builds against `gpui-kit` 1.1.0 on GPUI 0.3.0. Inside the app it is reached as `mui`, because `crates/codelore-app/src/mui.rs` re-exports it. The palette takes its row height from the crate's list (`ROW_HEIGHT`) to count how many rows fit a window.

## Used for

Imported by 5 source files. Main users:

- [[codelore-app]] — imports `*`, `contrast`
- [[Icons Module]] — imports `icons::CLOSE`, `icons::Glyph`, `icons::INFO`
- [[Palette Module]] — imports `list::ROW_HEIGHT`
- [[Zoom Module]] — imports `motion::scaled`, `scale::factor`, `scale::px`

## Configuration

- `crates/codelore-app/Cargo.toml` — declares the dependency: version `0.3.1`, locked `0.3.1`

## Wire-up

`crates/codelore-app/src/mui.rs` re-exports the whole crate with `pub use gpui_mui::*`, so the app's files write `mui::button::Button`, `mui::motion::scaled` and so on. A few files import the crate by its own name: `contrast` in the entry file (kept under its old path for the glass and the themes), and the icon types in [[Icons Module]].

The crate cannot know the app, so `main` lends it what it needs at start. First `mui::motion::speed::set` gets the value that `mui::motion::parse_scale` makes of the motion scale variable (`CODELORE_MOTION_SCALE`, read as `MOTION_SCALE` through `cl_core::env::var`). Then, in `init_app` and after `gpui_kit::init`, a `mui::Host` is filled with the app's name and logo, `glass::lend` and `themes::lend` add the glass and the brand colors, and `host.set` registers it. [[Zoom Module]] hands its factor to the crate's `scale` module and re-exports `factor` and `px`. `AppAssets` in [[Icons Module]] chains the app's own icons first and then the crate's `Assets`.

Entrances use the crate's `Enter`. The app adds `Enter::page()`, `Enter::card(i)` and `Enter::row(i)` in [[Entrances Module]], while `Enter::dialog()` and `Enter::toast()` are the crate's own, used for the palette, the diagram viewer and toasts.

The app's view modules under `crates/codelore-app/src/app/` draw the find card and the sidebar's filter with the crate's `IconButton`, `TextField` and `surfaces::paper`. The find card's reveal inset and the filter row's height both come from `mui::text_field::HEIGHT`.

Once in each frame the app calls `mui::motion::drawer` for the sidebar, the details pane and the sidebar's filter field. It takes a key and the wanted state and returns a number from 0 to 1 that eases toward it.

## Auth mode

No sign-in. It is a local library with no network access.

## Gotchas

- The crate is a separate repository. A change to a control or to motion is made there, published, and then the version in the app's manifest is raised. The workspace patches only `gpui-base`, so these crates are never a local copy.
- A weekly workflow compares the locked `gpui-mui` with crates.io and keeps one issue open while a newer one exists.
- Without a registered `Host` the controls draw plain opaque surfaces and a nameless toast header, with no error. `init_app` in the entry file registers it, after `gpui_kit::init`.
- The crate keeps the zoom factor and the motion speed. Two versions of it in one build would each hold their own copy, so zoom or motion speed would split.
- The motion speed is set first in `main`, before anything moves. Setting it later does not change an animation already running.
- The find card's layout depends on `mui::text_field::HEIGHT`, and a test ties `FIND_ICON_BUTTON` to the small icon button's padding. A new crate version that changes these sizes breaks them until the constants follow.
- `mui::motion::drawer` is driven by the call itself: call it in each frame for each drawer, or the value stops moving.
- Tests that need the app's bundled themes stay in `crates/codelore-app/src/mui.rs`, since the published crate cannot see them. One checks that the lifted autocomplete list keeps its text readable in every bundled dark theme.
- `gpui-kit` is pinned to an exact version beside this crate (`=1.1.0` now). Raise it only together with a `gpui-mui` that works with it. The workspace needs Rust 1.100.

## See also

- [[_index]]
