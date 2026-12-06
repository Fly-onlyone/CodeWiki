---
tags: [integration]
---

# gpui_kit

> External crate `gpui_kit`, imported by 20 source files.

## What it does

`gpui_kit` is the user interface toolkit of the desktop app. One dependency brings GPUI (the GPU-drawn UI framework with windows, elements, styling and animation), base helpers such as markdown and motion, ready components (inputs, scroll areas, a title bar, a theme), and default assets. The UI source files of `codewiki-app` import from it. The app also uses the `gpui-mui` crate, its port of Material UI and Motion. That crate lives in its own repository, is published on crates.io (0.1.0), depends only on `gpui_kit`, and is re-exported by the app as `crate::mui`. Buttons, checkboxes, tabs, selects and autocomplete sit in `gpui-mui` on top of the kit.

## Used for

Imported by 20 source files. Main users:

- [[Backdrop Module]] — imports `AnyElement`, `App`, `Bounds`, `ContentMask` and 25 more
- [[Diagrams Module]] — imports `Image`
- [[Doc View Module]] — imports `AnimationExt`, `AnyElement`, `App`, `Bounds` and 39 more
- [[Fonts Module]] — imports `App`
- [[Glass Module]] — imports `App`, `Div`, `Hsla`, `ParentElement` and 8 more
- [[Icons Module]] — imports `App`, `AssetSource`, `Hsla`, `Result` and 3 more
- [[Illustration Module]] — imports `*`, `component::ActiveTheme`, `component::Icon`, `component::Sizable` and 3 more
- [[Motion Module]] — imports `App`, `Global`

## Configuration

- `crates/codewiki-app/Cargo.toml` — declares the dependency: version `=0.9.1`, locked `0.9.1`

## Wire-up

The version is pinned exactly in the app's manifest (`=0.9.1`), because the API changes between releases. The published `gpui-mui` crate must work with the same kit version. Files import from `gpui_kit`, `gpui_kit::component` (theme, icons, inputs, title bar), `gpui_kit::base` (markdown, text, motion) and `gpui_kit::prelude`.

In `main`, the app is built with `gpui_kit::application().with_assets(icons::AppAssets)`. Before that, `main` passes `CODEWIKI_MOTION_SCALE` to the crate's `motion_scale::set`. In the run closure the order is: `gpui_kit::init`; then a `Host` of `gpui-mui` with the app's name and logo, filled by `glass::lend` and `themes::lend` and registered with `host.set`; then the app's `motion`, `backdrop` and `tab_prefs` init, `fonts::register`, `themes::init`, and `zoom::init`. Fonts come before any theme. Zoom comes after the themes because it reads the theme's sizes as its 100% sizes; it hands the factor to the crate's `scale` module.

The window is opened with `gpui_kit::open_window` and the Windows Mica backdrop. The [[Icons Module]] supplies `AppAssets`: the app's own SVG icons and logo first, then the `gpui-mui` assets, which fall back to the kit's defaults. The [[Glass Module]] and the [[Backdrop Module]] draw see-through surfaces over Mica. `BACKDROP_STRENGTH` is defined in `glass` and imported by `backdrop`, so the two depend on each other in one direction only.

Home's search field is a kit `InputState` owned by the app. The [[Doc View Module]] draws it and catches the kit's `Escape`, `MoveUp` and `MoveDown` actions first.

The note's body is a kit `TextViewState`. The app reads its headings and block positions to build the outline (see [[Outline Module]]), and `reading::sync_link_hover` sets `LinkHoverStyle`. The published base crate has neither, so the workspace patches `gpui-base` with a copy in `vendor`.

## Auth mode

No sign-in. It is a local library with no network access.

## Gotchas

- The version is pinned with `=`. Upgrade on purpose, and check that the published `gpui-mui` crate supports the new kit version before you rebuild.
- The outline and link hover depend on the patched `gpui-base` in `vendor`: `headings`, `block_top` and `LinkHoverStyle` do not exist in the published crate. After a kit upgrade, drop the patch or port it again.
- A font family the text system does not list falls back to the system font silently. `fonts::register` warns only in debug builds.
- The toolkit paints the theme background over the whole window, which hides the backdrop. After opening the window, `main` sets the root's background to transparent.
- The toolkit cannot blur content. The glass look comes from the window backdrop plus partly transparent colors, so check text contrast against each theme. `BACKDROP_STRENGTH` is asserted at most 0.3 at compile time.
- The kit's own components draw a few Lucide icons. They load only because the asset chain ends in the kit's assets, and a test checks it. Do not drop that fallback. An unknown icon path is an error, not a blank.
- Icon colors come from the theme: `icons::hue` names a theme color for each kind of icon.
- Without a registered `Host`, the `gpui-mui` controls draw plain opaque surfaces and a nameless toast header, with no error.
- A window started for the tray has never been on screen, so the app waits for its first activation before it shows it.
- A kit input hands on its `Search` (Ctrl+F) and `Escape` when it has no use for them; `main.rs` handles all three paths.
- `main.rs` imports `gpui_kit::*`, so a name clash is easy to cause.
- The tab bar is one tab stop. Each app tab gets a key, and its close button is out of the Tab order.

## See also

- [[_index]]
