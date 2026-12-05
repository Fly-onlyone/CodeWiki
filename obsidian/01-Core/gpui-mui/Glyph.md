---
tags: [core, gpui-mui]
---

# Glyph

> An icon: the path its SVG is served under.

## What it does

A `Glyph` is one icon. It is a small copy-able value that holds the asset path of an SVG, for example `icons/material/home.svg`. Buttons, menus, lists and rows take a `Glyph` instead of a string, so a wrong icon name is a compile error, not a missing picture. The type lives in the [[gpui-mui]] crate; the app re-exports it from its icons module and makes its own glyphs with it.

## Source

- `crates/gpui-mui/src/icons.rs` — definition of `Glyph`

## How it works

The crate has a few glyphs of its own (such as `CLOSE` and `INFO`, which its controls draw) and an `Assets` asset source that serves them. The app's [[Icons Module]] creates every glyph of its own with the `app_icons!` macro. For each name the macro makes a public constant, with a path under `icons/material/`, and embeds the SVG file from the app's `icons` folder with `include_bytes!` into a list called `EMBEDDED`. A missing file stops the build.

`Glyph` implements gpui-kit's `IconNamed`, whose `path` method returns the stored path. When a component draws the icon, GPUI asks the registered asset source for that path. The app's `AppAssets` looks in `EMBEDDED` first, then asks `gpui_mui::Assets`, which in turn falls back to the kit's own assets. The sidebar's collapse and expand buttons and the find bar's previous and next buttons use glyphs of their own, made the same way.

## Items

Declared as `pub struct Glyph`.

Members:

- `pub const fn new(path: &'static str) -> Self` — the icon served under `path` by the host's asset source.
- `pub const fn as_str(self) -> &'static str` — the path the icon is served under.
- `fn path(self) -> SharedString` — public method, returns `SharedString`; called by `Glyph::new`.

## Used by

- [[Doc Module]] — from `Aside`, `Choice`, `Row`, `new`
- [[Icons Module]] — from `for_command`, `for_theme`, `hue`, `tint`
- [[Autocomplete Module]] — from `Choice`, `new`
- [[List Module]] — from `ListFolder`, `new`
- [[Text Field Module]] — from `TextField`, `icon`
- [[Button]] — from `Button`, `icon`
- [[IconButton]] — from `IconButton`, `new`
- [[ListItemButton]] — from `ListItemButton`, `icon`

## Gotchas

- The field is private. In the app, make new glyphs only through `app_icons!`, so the file is embedded and the path starts with `icons/material/`. A test checks that every embedded file is a 24-unit SVG with a path.
- Two glyphs are equal when their paths are equal. The app's `hue` matches on glyph constants, so a new icon stays neutral until it gets an arm there.
- A path no one embedded goes on to the kit's assets, which will not have it either, so loading it is an error and nothing is drawn.
- A host must register an asset source that serves the glyphs it uses. The crate's `Assets` covers only the crate's own icons.

## See also

- [[_index]]
- [[Icons Module (gpui-mui)]]
