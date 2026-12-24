---
tags: [core, codelore-app, module]
---

# Themes Module

> Bundled color themes and theme switching.

## What it does

This module owns the color themes: it loads the bundled ones, loads the user's own, applies the chosen one, and remembers the choice. Twelve themes are bundled. GitHub (Dark Dimmed and Light), Everforest (Dark and Light), Solarized (Dark and Light) and Ayu (Mirage and Light) come dark and light. Dracula, Nord, Gruvbox Dark and Rosé Pine are dark only. Each was written from the palette its author publishes, with bundled fonts and a tighter radius, and every file names the palette author. Dark themes sit at a soft slate level, not near black. No two bundled themes of one mode share a main color, so each has a look of its own. User themes dropped in the `themes` folder of the app's data folder load too, and [[Standard Module]] redraws them on the reference families' levels. The module also defines `Brand`, the primary, secondary and tertiary colors that the rest of the UI asks for, and lends them to the controls of the published `gpui-mui` crate.

## Source

- `crates/codelore-app/src/themes.rs` — module `codelore_app::themes`

## How it works

`init` runs at start. It first captures a `Baseline` of fonts, radius and shadow before any theme is applied. Then it loads the bundled JSON files and every JSON file in the user folder into the kit's registry; a broken file is skipped with a message. It builds the `Catalog` of themes on offer, sorted dark first, then light, with bundled themes before the user's own. Finally `resolve` picks the theme from the saved setting and `apply` applies it.

`resolve` uses the saved name if the theme is still on offer. With no saved name it gives `DEFAULT_THEME`, which is GitHub Dark Dimmed. A saved name that is gone falls back to the default of its mode: `DEFAULT_LIGHT_THEME` (GitHub Light) when the name ends in " Light", else `DEFAULT_THEME`. The setting is then rewritten.

`apply` standardizes the config, restores the baseline, applies the config, tells the [[Win32 Module]] whether the theme is dark (`prefer_menu_mode`), and rebases zoom so sizes are those at 100% before scaling. `select` applies by name and saves the choice through [[Prefs Module]].

`Brand::of` maps primary to the theme's primary, secondary to its link color, and tertiary to its sidebar primary. The kit draws nothing in the third, so the app uses it for what should stand apart.

`lend` is called from `main` before the host is registered. It sets the `secondary` and `tertiary` functions of a `gpui_mui::Host` to read `Brand::of`, so the crate's controls (a list's subheader, the bar on a selected row) wear the theme's brand colors.

`glyph_tint` lightens or darkens a theme's menu icon, in its own hue, until it has 3:1 contrast on the popover surface.

## Items

- `const SETTING: &str` — name of the setting that remembers the chosen theme.
- `const DEFAULT_THEME: &str` — theme applied on first start.
- `const DEFAULT_LIGHT_THEME: &str` — theme applied when the saved one is gone and its name says it was light.
- `const MAIN_APART: f64` — the least the main colors of two bundled themes of one mode sit apart, in degrees of hue. Ayu Mirage's orange and Gruvbox's yellow are the nearest pair, 23 degrees apart.
- `pub struct Entry` — A theme the user can choose.
- `pub struct Brand` — the three colors a theme is known by. Each has its own work, so that a theme shows more than one hue:
  - `primary` fills what the user acts on and what is chosen: buttons, the active tab, the selection, the focus ring.
  - `secondary` is the color of links and of what is drawn as one: section labels, a note's title, list markers.
  - `tertiary` marks what stands apart from both: the bar of the selected row, kind labels, quotes, table heads and second-level headings.
  A theme file carries them in keys the kit already reads: `primary.background`, `link` and `sidebar.primary.background`. The kit draws nothing of its own in the third.
- `pub fn brand(cx: &App) -> Brand` — the brand colors of the active theme.
- `pub fn lend(host: &mut gpui_mui::Host)` — lend the `mui` controls the brand: their secondary and tertiary accents are the theme's.
- `const ICON_CONTRAST: f32` — an icon needs WCAG's 3:1 for graphics against what it is drawn on.
- `struct Catalog` — the themes on offer, built once at start.
- `struct Baseline` — fonts, radius and shadow as they were before any theme was applied. A theme file sets these only when it names them, and the values then stay for every later theme. Without a reset, a theme that names none of them would inherit the fonts and radius of whichever theme was active before. Captured before `zoom` starts, so the sizes are those at 100%.
- `pub fn init(cx: &mut App)` — load bundled and user themes, then apply the saved or default theme.
- `fn catalog(loaded: impl Iterator<Item = Entry>) -> Vec<Entry>` — the themes on offer, in menu order: the dark ones, then the light ones. In each mode the bundled themes come first, in `BUNDLED_NAMES` order, then the user's own by name.
- `fn to_hsla(rgb: Rgb) -> Hsla` — private function, returns `Hsla`; called by `glyph_tint`, `swatches`.
- `fn to_rgb(color: Hsla) -> Rgb` — private function, returns `Rgb`; called by `glyph_tint`.
- `fn swatches(config: &ThemeConfig) -> [Hsla; 4]` — the samples of a theme for the menu. A color the theme does not set is drawn as the kit would draw it: a link or a sidebar accent falls back to the primary color.
- `pub fn glyph_tint(color: Hsla, cx: &App) -> Hsla` — `color` for an icon on the active theme's menu. The icon of a theme in the menu is drawn in that theme's primary color, which was chosen for its own surfaces, not for these; it is lightened or darkened here, in its own hue, until it stands out.
- `fn resolve(saved: Option<&str>, entries: &[Entry]) -> (String, bool)` — the theme to start with, and whether the saved name must be replaced. A saved theme that is no longer on offer gives way to the default of its mode, as far as its name tells the mode.
- `pub fn entries(cx: &App) -> &[Entry]` — the themes the user can choose, in menu order.
- `pub fn select(name: &str, cx: &mut App) -> bool` — apply a theme by name and remember the choice. Returns false when no theme has that name.

And 2 more private items with no comment.

## Depends on

- [[Prefs Module]] — uses `dir`, `read`, `write`
- [[Bundled Themes Module]] — uses `BUNDLED`, `BUNDLED_NAMES`
- [[Standard Module]] — uses `readable_on`, `standardize`
- [[Win32 Module]] — uses `prefer_menu_mode`
- [[Zoom Module]] — uses `rebase_theme`

## Used by

- [[codelore-app]] — from `init_app`, `open_theme_menu`, `palette_matches`, `select_theme`
- [[Backdrop Module]] — from `shapes`, `sky`
- [[Reading Module]] — from `frame`, `style`
- [[Menus Module]] — from `theme_menu_item`
- [[Controls Module]] — from `choice_tint`

## Tested by

14 tests inline in `crates/codelore-app/src/themes.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/doc_view/tests.rs`

```sh
cargo test -p codelore-app themes::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app doc_view::tests::
```

## What the tests protect

Most tests inside `crates/codelore-app/src/themes.rs` read the bundled theme JSON files and measure them. They hold these promises:

- The bundled set is exactly the themes on the menu, with the right dark and light split, and both defaults are bundled names.
- Each reference family is one dark theme and one light theme named "<family> Light", so `resolve` can tell the mode of a missing theme from its name.
- No two bundled themes of one mode have main colors closer than `MAIN_APART`. Each theme's secondary and tertiary hues stand apart from the primary and, except for Rosé Pine, from the status colors.
- Every bundled theme names the bundled fonts and uses only color keys the theme schema knows.
- Colors that carry text pass WCAG AA on the reading pane, its cards and its tinted page. Icon hues pass 3:1 on the page, the sidebar and every other theme's menu.
- The selected row, a hovered link and a switched-on icon stay readable.
- Text under the wash of a search match stays readable. The match's wash differs from what is under it, and the current match can be told from the others.
- `catalog` puts dark before light and bundled before user themes. `resolve` keeps a saved theme that exists and falls back to the default of its mode. `swatches` falls back to the primary color for a missing link or sidebar color.

The index also lists `crates/codelore-app/src/app/tests.rs` and `crates/codelore-app/src/doc_view/tests.rs`, but neither checks anything about themes.

Unprotected: everything that needs a running app. No test calls `init`, `apply`, `select`, `lend`, `brand` or `glyph_tint`, so user theme files, the baseline reset, the Windows menu mode call and the saved choice are unchecked. The contrast tests read bundled files only.

## Gotchas

- Without the baseline reset, a theme that names no fonts or radius would inherit those of the previously active theme.
- The baseline must be captured before zoom starts, or it would hold scaled sizes.
- A saved theme that no longer exists falls back to the default of its mode, judged only by whether its name ends with Light, and the setting is rewritten.
- Names matter: the bundled list decides which themes skip standardizing. A user theme with the same name as a bundled one is treated as bundled.
- `lend` only fills the `Host` it is given. Forget to call it in `main` and the controls still draw, with the kit's plain colors, so nothing fails loudly.
- `MAIN_APART` (20 degrees of hue) exists only in test builds. The nearest pair now is Ayu Mirage's orange and Gruvbox's yellow, 23 degrees. A new theme, or a changed main color, can break this.
- The find-in-note washes are tuned in `crates/codelore-app/src/app/find_card.rs`, but the contrast test that guards them lives here and calls `current_find_wash` and `other_find_wash`. Changing them there can fail a theme test here.
- The bundled theme files and their menu order are in [[Bundled Themes Module]], which both this module and [[Standard Module]] read. Add a theme there, not here.
- Theme files are embedded in the program at build time; editing them needs a rebuild.

## See also

- [[_index]]
- [[codelore-app]]
