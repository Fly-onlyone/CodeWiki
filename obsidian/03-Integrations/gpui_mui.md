---
tags: [integration]
---

# gpui_mui

> External crate `gpui_mui`, imported by 4 source files.

## What it does

`gpui-mui` is an unofficial port of Material UI components and Motion springs to GPUI: buttons, checkboxes, tabs, menus, selects, autocomplete, snackbars, icons and motion helpers, drawn to Material UI's measurements on top of `gpui_kit`. It used to be a crate of this workspace. It now lives in its own repository (https://github.com/Fly-onlyone/gpui-mui) and is published on crates.io as 0.1.0, and `codewiki-app` depends on that published version. Its old notes were removed from this wiki with the code. Inside the app the crate is reached as `mui`, because `crates/codewiki-app/src/mui.rs` re-exports it.

## Used for

Imported by 4 source files. Main users:

- [[Icons Module]] — imports `icons::CLOSE`, `icons::Glyph`, `icons::INFO`
- [[Mui Module]] — imports `*`
- [[Zoom Module]] — imports `motion_scale::scaled`, `scale::factor`, `scale::px`
- [[codewiki-app]] — imports `contrast`

## Configuration

- `crates/codewiki-app/Cargo.toml` — declares the dependency: version `0.1.0`, locked `0.1.0`

## Wire-up

`crates/codewiki-app/src/mui.rs` is one line of code, `pub use gpui_mui::*`, so the app's files write `mui::button::Button`, `mui::motion::scaled` and so on. A few files import the crate by its own name: `contrast` in the entry file, and the icon types in [[Icons Module]].

The crate cannot know the app, so `main` lends it what it needs at start. First `mui::motion_scale::set` gets the `CODEWIKI_MOTION_SCALE` value. Then, inside the run closure and after `gpui_kit::init`, a `mui::Host` is filled with the app's name and logo, `glass::lend` and `themes::lend` add the glass and the brand colors, and `host.set` registers it. [[Zoom Module]] hands its factor to the crate's `scale` module and re-exports `factor` and `px`. `AppAssets` in [[Icons Module]] chains the app's own icons first and then the crate's `Assets`.

The entry file also draws the find card and the sidebar's search icon with the crate's `IconButton`, `TextField` and `surfaces::paper` (the menus' shadow). It sizes the card from `mui::text_field::HEIGHT` and colors matches with `mui::interaction::found`.

Once in each frame the app calls `mui::motion::drawer` for the sidebar, the details pane and the sidebar's filter field. The call takes a key, the wanted state (open or closed) and returns a number from 0 to 1 that eases toward it; the filter field's size follows that number (`filter_reveal`), so it slides open and closed.

## Auth mode

No sign-in. It is a local library with no network access.

## Gotchas

- The crate is a separate repository now. A change to a control is made there, published, and then the version in the app's manifest is raised; editing this workspace does not change it.
- Without a registered `Host` the controls draw plain opaque surfaces and a nameless toast header, with no error.
- The crate keeps the zoom factor and the motion scale. Two versions of it in one build would each hold their own copy, so zoom or motion speed would split.
- The find card's reveal inset and the room above the note's start are computed from `mui::text_field::HEIGHT`, and a test ties `FIND_ICON_BUTTON` to the small icon button's padding. `find_card` uses that size to decide which parts fit the card's box: it gives up the two step buttons first, then the counter, then narrows the field down to `FIND_FIELD_LEAST`. A new crate version that changes these sizes breaks the card's layout until the constants follow.
- `mui::motion::drawer` is driven by the call itself: the app must call it in each frame for each drawer, or the value stops moving. The sidebar filter's fold (`fold_filter`) only flips the wanted state, and it runs when the left button is released outside the header and field, not at the press; the slide is the crate's.
- Tests that need the app's bundled themes stay in `crates/codewiki-app/src/mui.rs`, since the published crate has no access to them.
- The crate depends on `gpui_kit`; keep both on versions that fit each other.

## See also

- [[_index]]
