---
tags: [integration]
---

# gpui_kit

> External crate `gpui_kit`, imported by 21 source files.

## What it does

GPUI Kit (`gpui_kit`) is the user interface toolkit of the desktop app. One dependency brings GPUI (the GPU-drawn UI framework with windows, elements, styling and animation), base helpers such as markdown and text, ready components (inputs, scroll areas, a title bar, a theme), and default assets. The UI source files of `codewiki-app` import from it. Version 1.0.0 runs on Zed's published GPUI 0.3.0. The app also uses the `gpui-mui` crate (GPUI MUI 0.3.1), its port of Material UI. That crate lives in its own repository, is published on crates.io, depends on `gpui_kit` and on the motion crate `gpui-kinetic` (GPUI Kinetic 0.2.1), and is re-exported by the app as `crate::mui`. Buttons, checkboxes, tabs, selects, autocomplete and the app's springs and entrances sit in those two crates on top of the kit.

## Used for

Imported by 21 source files. Main users:

- [[App Module]] — imports `Bounds`, `DEFAULT_WINDOW_SIZE`, `Keystroke`, `point` and 2 more
- [[Backdrop Module]] — imports `AnyElement`, `App`, `Bounds`, `ContentMask` and 27 more
- [[Doc View Module]] — imports `AnimationExt`, `AnyElement`, `App`, `Bounds` and 44 more
- [[Efficiency Module]] — imports `App`, `Global`, `Task`
- [[Fonts Module]] — imports `App`
- [[Glass Module]] — imports `App`, `Div`, `Hsla`, `ParentElement` and 8 more
- [[Icons Module]] — imports `App`, `AssetSource`, `Hsla`, `Result` and 3 more
- [[Illustration Module]] — imports `*`, `component::ActiveTheme`, `component::Icon`, `component::Sizable` and 3 more

## Configuration

- `crates/codewiki-app/Cargo.toml` — declares the dependency: version `=1.0.0`, locked `1.0.0`

## Wire-up

The version is pinned exactly in the app's manifest (`=1.0.0`), because the API changes between releases. The published `gpui-mui` crate must work with the same kit version. Files import from `gpui_kit`, `gpui_kit::component` (theme, icons, inputs, title bar), `gpui_kit::base` (markdown, text, motion) and `gpui_kit::prelude`.

In `main`, the app is built with `gpui_kit::application().with_assets(icons::AppAssets)`. In `init_app` the order is: `gpui_kit::init`; then a `mui::Host`, filled by `glass::lend` and `themes::lend` and registered with `host.set`; then `motion`, `backdrop` and `tab_prefs` init, `fonts::register`, `themes::init`, and `zoom::init`. Fonts come before any theme. Zoom comes after the themes because it reads their sizes.

The window is opened with `gpui_kit::open_window` and the Windows Mica backdrop. The [[Icons Module]] supplies `AppAssets`: the app's own icons first, then the `gpui-mui` assets, which fall back to the kit's defaults.

The app owns three kit `InputState`s that are search fields: Home's search, the sidebar's filter and the find card's field. When Ctrl+F finds the find bar open, `open_find` calls the field's `focus` and `select_all`. The [[Doc View Module]] draws Home's field and catches `Escape`, `MoveUp` and `MoveDown` first.

The note's body is a kit `TextViewState`. The app reads its headings and block positions for the outline (see [[Outline Module]]). `reading::sync_link_hover` hands a `LinkHoverStyle` to the text view as a global while rendering. While find is open, `mark_finds` calls `set_reveal_inset` and `space_for_find` calls `set_top_space`, then asks for a redraw with `doc_view::notify_after_draw`. The published base crate lacks the link underline and these calls, so the workspace patches `gpui-base` with a copy in `vendor/gpui-base`.

## Auth mode

No sign-in. It is a local library with no network access.

## Gotchas

- The version is pinned with `=` in the app's manifest. Upgrade on purpose, and check that the published `gpui-mui` crate supports the new kit version first. The lock file holds `gpui-kit` 1.0.0 from crates.io and `gpui-mui` 0.3.1, and `gpui-base` as the local copy: it has no registry source. A weekly workflow opens an issue when crates.io has a newer kit, because Dependabot ignores it.
- The workspace needs Rust 1.100 for GPUI 0.3.0, which calls `str::trim_prefix`.
- The kit's release colors a hovered link but does not underline it. `LinkHoverStyle` in the patched `gpui-base` adds the underline. The outline calls (`headings`, `block_top`), `set_reveal_inset` and `set_top_space` are the patch's too. After a kit upgrade, drop the patch or port it again.
- `set_top_space` is drawn only by a scrollable text view, and the app asks for a redraw after it changes (`doc_view::notify_after_draw`). The room is handed back when find closes.
- A font family the text system does not list falls back to the system font silently. `fonts::register` warns only in debug builds.
- The toolkit paints the theme background over the whole window, which hides the backdrop. The app clears the root's background in a `window.defer` inside the window's build closure.
- The toolkit cannot blur content. The glass look comes from the window backdrop plus partly transparent colors, so check text contrast against each theme.
- A card has a wide shadow. A stat tile calls `shadow_none`, or its shadow would lie over the tile before it.
- The kit's own components draw a few Lucide icons. They load only because the asset chain ends in the kit's assets.
- A window started for the tray waits for its first activation before the app shows it.
- A kit input hands on `Search` (Ctrl+F) and `Escape` when it has no use for them. The root's key handlers take them.

## See also

- [[_index]]
