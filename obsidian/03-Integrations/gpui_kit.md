---
tags: [integration]
---

# gpui_kit

> External crate `gpui_kit`, imported by 37 source files.

## What it does

`gpui_kit` is the user interface toolkit of the desktop app. One dependency brings GPUI (the GPU-drawn UI framework with windows, elements, styling and animation), base helpers such as markdown and motion, ready components (inputs, scroll areas, a title bar, a theme), and default assets. The UI source files of `codewiki-app` import from it, and the app has no other UI library. Building blocks written in the app, such as buttons, checkboxes and autocomplete, sit on top of it.

## Used for

Imported by 37 source files. Main users:

- [[Autocomplete Module]] — imports `Anchor`, `App`, `Bounds`, `ElementId` and 18 more
- [[Backdrop Module]] — imports `AnyElement`, `App`, `Bounds`, `ContentMask` and 25 more
- [[Base Module]] — imports `App`, `BoxShadow`, `ClickEvent`, `Div` and 16 more
- [[Button Module]] — imports `App`, `BoxShadow`, `ClickEvent`, `ElementId` and 22 more
- [[Checkbox Module]] — imports `App`, `ElementId`, `Hsla`, `InteractiveElement` and 11 more
- [[Diagrams Module]] — imports `Image`
- [[Doc View Module]] — imports `AnimationExt`, `AnyElement`, `App`, `Bounds` and 39 more
- [[Feedback Module]] — imports `Animation`, `AnimationExt`, `AnyView`, `App` and 15 more

## Configuration

- `crates/codewiki-app/Cargo.toml` — declares the dependency: version `=0.9.1`, locked `0.9.1`

## Wire-up

The version is pinned exactly in the app's manifest (`=0.9.1`), because the API changes between releases. Files import from `gpui_kit`, `gpui_kit::component` (theme, icons, inputs, title bar), `gpui_kit::base` (markdown, text, motion) and `gpui_kit::prelude`.

In `main`, the app is built with `gpui_kit::application().with_assets(icons::AppAssets)`. Inside the run closure the setup order is: `gpui_kit::init`, then the app's `motion`, `backdrop` and `tab_prefs` init, then `fonts::register`, then `themes::init`, then `zoom::init`. Fonts come before any theme is applied. Zoom comes after the themes because it reads the theme's sizes as its 100% sizes.

The window is opened with `gpui_kit::open_window` and the Windows Mica backdrop. The [[Icons Module]] supplies `AppAssets`: the app's own SVG icons and logo first, then the kit's default assets. The [[Glass Module]] and the [[Backdrop Module]] read the active theme and draw see-through surfaces over Mica. `BACKDROP_STRENGTH`, how strongly a drifting shape colors the sky, is defined in `glass` and imported by `backdrop`, so the two modules depend on each other in one direction only. The bundled themes live in `bundled_themes`, which `themes`, `standard` and the tests in `glass` and `icons` all read.

Home's search field is a kit `InputState` owned by the app. The [[Doc View Module]] draws it and catches the kit's `Escape`, `MoveUp` and `MoveDown` actions before the input uses them.

The note's body is a kit `TextViewState`. The app reads its headings and block positions, and scrolls its list, to build the outline (see [[Outline Module]]). `reading::sync_link_hover` sets `LinkHoverStyle` from the active theme. The published base crate has neither, so the workspace patches `gpui-base` with a copy in `vendor` (`[patch.crates-io]` in the root manifest).

## Auth mode

No sign-in. It is a local library with no network access.

## Gotchas

- The version is pinned with `=`. Changing it can break many files at once, so upgrade on purpose and rebuild everything.
- The outline and link hover depend on the patched `gpui-base` in `vendor`: `headings`, `block_top` and `LinkHoverStyle` do not exist in the published crate. After a kit upgrade, drop the patch or port it again.
- A font family the text system does not list falls back to the system font silently. `fonts::register` warns only in debug builds, and a test compares family names with the bundled themes.
- The toolkit paints the theme background over the whole window, which hides the backdrop. After opening the window, `main` sets the root's background to transparent.
- The toolkit cannot blur content inside a window. The glass look comes from the window backdrop plus partly transparent colors, so check text contrast against each theme. `BACKDROP_STRENGTH` is asserted at most 0.3 at compile time.
- The kit's own components draw a few Lucide icons. They load only because `AppAssets` falls back to the kit's assets, and a test checks it. Do not drop that fallback. An unknown icon path is an error, not a blank.
- Icon colors come from the theme, not from the SVG files: `icons::hue` names a theme color for each kind of icon.
- A window started for the tray has never been on screen. GPUI places it when it is first activated, so the app waits for that before it shows the window.
- A kit input hands on its `Search` (Ctrl+F) and its `Escape` when it has no use for them, and the note's view has no `Escape` action at all, so it arrives as a plain key press. `main.rs` handles all three paths.
- `main.rs` imports `gpui_kit::*`, so a name clash is easy to cause.

## See also

- [[_index]]
