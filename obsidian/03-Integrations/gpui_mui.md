---
tags: [integration]
---

# gpui_mui

> External crate `gpui_mui`, imported by 4 source files.

## What it does

`gpui-mui` is an unofficial port of Material UI components to GPUI: buttons, checkboxes, tabs, menus, selects, autocomplete, snackbars, icons and motion helpers, drawn to Material UI's measurements on top of `gpui_kit`. Its springs and entrance animations come from a second published crate, `gpui-kinetic` (GPUI Kinetic 0.2.1), which `gpui-mui` 0.3 depends on. The app does not name `gpui-kinetic` in its manifest. The crate lives in its own repository (https://github.com/Fly-onlyone/gpui-mui) and is published on crates.io, and `codewiki-app` depends on version 0.3.0, built for `gpui-kit` 1.0.0 on GPUI 0.3.0. Inside the app it is reached as `mui`, because `crates/codewiki-app/src/mui.rs` re-exports it.

## Used for

Imported by 4 source files. Main users:

- [[Icons Module]] — imports `icons::CLOSE`, `icons::Glyph`, `icons::INFO`
- [[Mui Module]] — imports `*`
- [[Zoom Module]] — imports `motion::scaled`, `scale::factor`, `scale::px`
- [[codewiki-app]] — imports `contrast`

## Configuration

- `crates/codewiki-app/Cargo.toml` — declares the dependency: version `0.3.0`, locked `0.3.0`

## Wire-up

`crates/codewiki-app/src/mui.rs` is one line of code, `pub use gpui_mui::*`, so the app's files write `mui::button::Button`, `mui::motion::scaled` and so on. A few files import the crate by its own name: `contrast` in the entry file, and the icon types in [[Icons Module]].

The crate cannot know the app, so `main` lends it what it needs at start. First `mui::motion::speed::set` gets the value that `mui::motion::parse_scale` makes of `CODEWIKI_MOTION_SCALE`. Then, inside the run closure and after `gpui_kit::init`, a `mui::Host` is filled with the app's name and logo, `glass::lend` and `themes::lend` add the glass and the brand colors, and `host.set` registers it. [[Zoom Module]] hands its factor to the crate's `scale` module and re-exports `factor` and `px`. `AppAssets` in [[Icons Module]] chains the app's own icons first and then the crate's `Assets`.

Entrances use the crate's `Enter`. The app adds `Enter::page()`, `Enter::card(i)` and `Enter::row(i)` in [[Entrances Module]], while `Enter::dialog()` and `Enter::toast()` are the crate's own functions, used for the palette, the diagram viewer and toasts.

The entry file also draws the find card and the sidebar's search icon with the crate's `IconButton`, `TextField` and `surfaces::paper`. It sizes the card from `mui::text_field::HEIGHT` and colors matches with `mui::interaction::found`.

Once in each frame the app calls `mui::motion::drawer` for the sidebar, the details pane and the sidebar's filter field. It takes a key and the wanted state and returns a number from 0 to 1 that eases toward it.

## Auth mode

No sign-in. It is a local library with no network access.

## Gotchas

- The crate is a separate repository. A change to a control or to motion is made there, published, and then the version in the app's manifest is raised. The lock file holds `gpui-mui` 0.3.0 and `gpui-kinetic` 0.2.1, both from crates.io. The workspace patches only `gpui-base`, so these two are never a local copy.
- A weekly workflow compares the locked `gpui-mui` with crates.io and keeps one issue open while a newer one exists.
- Without a registered `Host` the controls draw plain opaque surfaces and a nameless toast header, with no error.
- The crate keeps the zoom factor and the motion speed. Two versions of it in one build would each hold their own copy, so zoom or motion speed would split.
- Since 0.2 the motion scale is `mui::motion::speed::set` with `mui::motion::parse_scale`, and `Enter::dialog()` and `Enter::toast()` are functions.
- The find card's layout depends on `mui::text_field::HEIGHT`, and a test ties `FIND_ICON_BUTTON` to the small icon button's padding. A new crate version that changes these sizes breaks the card until the constants follow.
- `mui::motion::drawer` is driven by the call itself: call it in each frame for each drawer, or the value stops moving.
- Tests that need the app's bundled themes stay in `crates/codewiki-app/src/mui.rs`, since the published crate cannot see them.
- The crate depends on `gpui_kit`; keep both on versions that fit each other (`gpui-kit` is pinned to exactly 1.0.0 in the app's manifest). The workspace needs Rust 1.100. `FixedRem` in [[Zoom Module]] relies on GPUI's own `IntoElement` impl for elements.

## See also

- [[_index]]
