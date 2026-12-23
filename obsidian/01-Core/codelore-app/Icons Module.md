---
tags: [core, codelore-app, module]
---

# Icons Module

> Icons, and the asset source that serves them.

## What it does

This module holds the CodeLore app's own icons, and serves them to GPUI. The icons are Material Icons: SVG files built from the path data of `@mui/icons-material`, compiled into the program. Each one is a named constant of type `Glyph`. The `Glyph` type itself, the few icons the controls draw (such as `CLOSE` and `INFO`) and the base asset source live in the published `gpui-mui` crate, which has its own repository; this module re-exports them. The module also holds the app logo (`logo/codelore.png`), maps themes and palette commands to icons, and decides which icons are drawn in a theme color.

## Source

- `crates/codelore-app/src/icons.rs` — module `codelore_app::icons`

## How it works

The `app_icons!` macro turns each line into a `Glyph` constant under `icons/material/` and adds the SVG bytes to one `EMBEDDED` list. Some constants serve one place only: `HISTORY` is the toolbar's Open recent menu, `AGENT` the agent view of a note, `WAITING` the Waiting notes page, `CONNECTED` the toast that says the backend answers again, and `COLLAPSE_ALL`, `EXPAND_ALL`, `FIND_PREVIOUS` and `FIND_NEXT` the sidebar's folder buttons and the find bar. The theme icons are one per family: GitHub, Everforest, Solarized, Ayu, Dracula, Nord, Gruvbox and Rose Pine.

`AppAssets` is the asset source the app registers at startup in `main`. Its `load` method first answers the logo path with the embedded PNG, then looks the path up in `EMBEDDED`, and otherwise passes the request to `gpui_mui::Assets`, which serves the crate's own icons and hands the rest to gpui-kit's defaults. `list` merges both sources and drops duplicates.

Three small functions choose icons. `for_theme` maps a theme name to its icon. It strips a " Light" suffix, then matches either the family's dark name (such as "Ayu Mirage") or its bare family name (such as "Ayu"), so "Ayu Light" and "Ayu Mirage" share one icon. An unknown theme gets the palette icon. `for_command` gives the icon for each palette entry; a command with a settings category takes the category's own icon. `hue` says which theme color an icon wears in the sidebar and toolbar (only home, map, new tab, overview, theme, folder, note, graph and hotspots have one), and `tint` turns that hue into a color in the active theme; all other icons, such as back and close, stay neutral.

## Items

- `const FOLDER_PATH: &str` — where the app's icons are served, apart from the kit's under `icons/` and the `gpui-mui` crate's.
- `app_icons` — declare the app's icons: embed each file, and name it as a constant.
- `pub fn for_theme(name: &str) -> Glyph` — the icon that stands for the theme `name` in the theme menu. A light theme shares the icon of its dark twin, which is named after the family and its dark variant; a theme the app does not know, such as one of the user's own, takes the palette.
- `pub const LOGO: &str` — the app's own logo, the same art as its Windows icon, served under this path. Draw it with `img(icons::LOGO)`.
- `pub const LOGO_BYTES: &[u8]` — the logo's PNG file, which the header of a Windows notification shows too (`identity.rs`).
- `pub fn for_command(command: &Command) -> Glyph` — the icon shown beside a palette entry.
- `pub enum Hue` — the theme color an icon is drawn in, so that the chrome carries the theme's palette and each kind of thing keeps the same color.
- `pub fn hue(icon: Glyph) -> Option<Hue>` — the hue of `icon` in the sidebar and the toolbar, or `None` for an icon that stays neutral, such as back or close.
- `pub fn tint(icon: Glyph, cx: &App) -> Option<Hsla>` — `hue` in the active theme.
- `pub struct AppAssets` — the app's asset source: its own icons first, then the `gpui-mui` crate's, which hands the rest to gpui-kit's defaults, which the kit's components need.

## Depends on

- [[Palette Module]] — uses `Command`

## Used by

- [[codelore-app]] — from `init_app`, `main`, `palette_view`, `recent_menu_view`
- [[Doc View Module]] — from `draw`, `stat_tile`
- [[Controls Module]] — from `caption`, `choice_tint`
- [[Reading Module]] — from `heading_hue`, `style`
- [[Settings Pages Module]] — from `appearance`, `appearance_offers_every_theme_and_animation_choice`
- [[Menus Module]] — from `theme_menu_item`
- [[Render Module (app)]] — from `title_bar`

## Tested by

7 tests inline in `crates/codelore-app/src/icons.rs`.

- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app icons::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The tests are unit tests inside `crates/codelore-app/src/icons.rs`. They go through `AppAssets`, the same path GPUI uses, so they check what the program really serves.

They hold these promises:

- Every embedded icon loads through `AppAssets`, lies under the app's icon folder, is an SVG on a 24 unit grid, and holds a path.
- The logo loads and is a PNG.
- The few icons that the kit's components and the `gpui-mui` crate draw still load, so the fallback to those sources works.
- A listing has no path twice and holds more than the app's own icons.
- The four kinds of sidebar row (map, overview, folder, note) have different hues, and back and close stay neutral.
- Each dark bundled theme has an icon of its own, a light theme shares its dark twin's icon, and an unknown theme gets the palette icon.
- A path that does not exist is an error, not an empty answer.

What they leave unprotected: whether an icon looks right, the hue of icons not listed in the test (home, new tab, graph, hotspots), and `for_command`: it has no test, since the compiler forces an arm for each command. A wrong icon for a command passes. The tint in the active theme is not checked, because it needs a running app. The theme test reads the list `BUNDLED_NAMES`, so a theme added at the end of the list must fit its eight and four split.

## Gotchas

- `for_command` matches every `Command` with no fallback arm. A new palette command will not compile until it gets an icon.
- `for_theme` matches theme names as strings. A renamed bundled theme silently falls back to the palette icon, until the theme-icon test catches it. That test reads `BUNDLED_NAMES`: the first eight are the dark themes and must each have an icon of their own, and the last four are the light ones, which must share the icon of their dark twin in the same order.
- A family with a dark and a light theme needs its dark name and its bare family name in `for_theme`. The light name reaches the match with " Light" stripped, so it only works if the bare name is listed.
- An icon missing from `hue` has no color. Add an arm if a new icon should follow the theme.
- `LOGO_BYTES` is also what the Windows notification header shows. [[Identity Module]] writes it to disk, so a change to the logo file changes both.
- `Glyph`, `CLOSE` and `INFO` are not defined here. They come from the `gpui-mui` crate, which lives in its own repository. A change to them is made and released there, then taken by raising the crate's version in `crates/codelore-app/Cargo.toml`.
- Tests require each SVG to start with `<svg`, use a 24 unit view box and have a path. A file from another icon set may fail them.
- `list` must not return a path twice. A test checks it.

## See also

- [[_index]]
- [[codelore-app]]
