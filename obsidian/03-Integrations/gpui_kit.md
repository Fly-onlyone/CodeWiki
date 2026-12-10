---
tags: [integration]
---

# gpui_kit

> External crate `gpui_kit`, imported by 19 source files.

## What it does

`gpui_kit` is the user interface toolkit of the desktop app. One dependency brings GPUI (the GPU-drawn UI framework with windows, elements, styling and animation), base helpers such as markdown and motion, ready components (inputs, scroll areas, a title bar, a theme), and default assets. The UI source files of `codewiki-app` import from it. The app also uses the `gpui-mui` crate, its port of Material UI and Motion. That crate lives in its own repository, is published on crates.io (0.1.0), depends only on `gpui_kit`, and is re-exported by the app as `crate::mui`. Buttons, checkboxes, tabs, selects and autocomplete sit in `gpui-mui` on top of the kit.

## Used for

Imported by 19 source files. Main users:

- [[Backdrop Module]] — imports `AnyElement`, `App`, `Bounds`, `ContentMask` and 25 more
- [[Doc View Module]] — imports `AnimationExt`, `AnyElement`, `App`, `Bounds` and 39 more
- [[Fonts Module]] — imports `App`
- [[Glass Module]] — imports `App`, `Div`, `Hsla`, `ParentElement` and 8 more
- [[Icons Module]] — imports `App`, `AssetSource`, `Hsla`, `Result` and 3 more
- [[Illustration Module]] — imports `*`, `component::ActiveTheme`, `component::Icon`, `component::Sizable` and 3 more
- [[Motion Module]] — imports `App`, `Global`
- [[Outline Module]] — imports `EntityId`, `base::text::DocumentHeading`

## Configuration

- `crates/codewiki-app/Cargo.toml` — declares the dependency: version `=0.9.1`, locked `0.9.1`

## Wire-up

The version is pinned exactly in the app's manifest (`=0.9.1`), because the API changes between releases. The published `gpui-mui` crate must work with the same kit version. Files import from `gpui_kit`, `gpui_kit::component` (theme, icons, inputs, title bar), `gpui_kit::base` (markdown, text, motion) and `gpui_kit::prelude`.

In `main`, the app is built with `gpui_kit::application().with_assets(icons::AppAssets)`. Before that, `main` passes `CODEWIKI_MOTION_SCALE` to the crate's `motion_scale::set`. In the run closure the order is: `gpui_kit::init`; then a `Host` of `gpui-mui`, filled by `glass::lend` and `themes::lend` and registered with `host.set`; then `motion`, `backdrop` and `tab_prefs` init, `fonts::register`, `themes::init`, and `zoom::init`. Fonts come before any theme. Zoom comes after the themes because it reads their sizes.

The window is opened with `gpui_kit::open_window` and the Windows Mica backdrop. The [[Icons Module]] supplies `AppAssets`: the app's own icons first, then the `gpui-mui` assets, which fall back to the kit's defaults.

The app owns three kit `InputState`s that are search fields: Home's search, the sidebar's filter and the find card's field. The sidebar's filter shows after its search icon is pressed. It folds away (`fold_filter`) when the left button is released outside the sidebar's header and the field (`on_mouse_down_out` only notes the press, `on_mouse_up_out` folds), or when the field loses focus; the text stays. It slides through `mui::motion::drawer`. The [[Doc View Module]] draws Home's field and catches `Escape`, `MoveUp` and `MoveDown` first.

The note's body is a kit `TextViewState`. The app reads its headings and block positions for the outline (see [[Outline Module]]) and sets `LinkHoverStyle`. While find is open it calls `set_reveal_inset`, so a revealed match stays below the find card, and `set_top_space` (through `space_for_find`), which gives the view room above its first block as tall as the card. The published base crate has none of these, so the workspace patches `gpui-base` with a copy in `vendor`.

## Auth mode

No sign-in. It is a local library with no network access.

## Gotchas

- The version is pinned with `=`. Upgrade on purpose, and check that the published `gpui-mui` crate supports the new kit version first.
- The outline, link hover, reveal inset and top space depend on the patched `gpui-base` in `vendor`: `headings`, `block_top`, `LinkHoverStyle`, `set_reveal_inset` and `set_top_space` do not exist in the published crate. After a kit upgrade, drop the patch or port it again.
- `set_top_space` is drawn only by a scrollable text view, and the app asks for a redraw after it changes (`doc_view::notify_after_draw`). The room is handed back when find closes or the body becomes another view.
- A font family the text system does not list falls back to the system font silently. `fonts::register` warns only in debug builds.
- The toolkit paints the theme background over the whole window, which hides the backdrop. After opening the window, `main` sets the root's background to transparent.
- The toolkit cannot blur content. The glass look comes from the window backdrop plus partly transparent colors, so check text contrast against each theme. `BACKDROP_STRENGTH` is asserted at most 0.3 at compile time.
- The kit's own components draw a few Lucide icons. They load only because the asset chain ends in the kit's assets. An unknown icon path is an error, not a blank.
- Without a registered `Host`, the `gpui-mui` controls draw plain opaque surfaces with no error.
- A window started for the tray waits for its first activation before the app shows it.
- A kit input hands on `Search` (Ctrl+F) and `Escape` when it has no use for them; `main.rs` handles all three paths.
- The find card never leaves its box: when narrow, `find_card` gives up the step buttons first and the counter second. Enter and Shift+Enter still step. Then the field narrows down to `FIND_FIELD_LEAST`.
- `main.rs` imports `gpui_kit::*`, so a name clash is easy.

## See also

- [[_index]]
