---
tags: [core, codelore-app, module]
---

# Glass Module

> Glass: how see-through each surface is.

## What it does

The app window sits on the Windows Mica backdrop (the blurred wallpaper), and every surface in it is the theme's color at less than full opacity. This module decides how see-through each surface is. Glass is the look this gives.

There are three kinds of surface. The pane carries the page text and must stay readable. The chrome is the frame around it: title bar, sidebar, toolbar, tabs and details. The margin is the empty side of a page beside its reading column. It holds no text, so it can be the clearest.

The levels are not fixed. Each surface is made as clear as it can be while its text keeps the contrast that Contrast Module asks for, so a theme with weak text gets denser glass. Surfaces and borders are tinted a little toward the theme's primary color, to give every theme a mood. The [[Backdrop Module]] draws drifting soft colors under every surface, and a sky of notes and links in the margins and behind the sidebar and the details pane; this module also says how strongly that sky may show behind those two panes.

## Source

- `crates/codelore-app/src/glass.rs` — module `codelore_app::glass`

## How it works

`Levels::for_window` reads the active theme and whether Windows is in dark mode. It tints the background toward the primary color for the pane and the chrome, and passes both to `Levels::compute` with the three text colors (foreground, muted, link). The app keeps the result as a global for controls that are not handed it.

`Levels::compute` asks `contrast::fit_alpha` for the lowest opacity that keeps every text readable. The pane is checked against any backdrop, black or white. The chrome depends on whether theme and system mode match. When both are dark or both light, `matched_backdrop` gives a narrow range of what can be behind the chrome, and a low floor (`CHROME_MATCHED_FLOOR`, 0.62) is enough. When they differ, the floor is 0.86 against any backdrop. The chrome is then capped at the pane's opacity. The margin takes `MARGIN_MATCHED` (0.35) on a match, else the chrome's value.

The chrome's opacity is fitted to the drifting shapes at `BACKDROP_STRENGTH`, so a sky color beyond that limit (lighter on a dark system, darker on a light one) could break text contrast. `sky_behind_chrome` answers for each sky color with a share from 0 to 1. On a mismatch it returns 1 for all, since the chrome already allows any backdrop. On a match, `sky_share` tries 20 steps from full strength downward and takes the first share at which every text stays readable over both ends of the backdrop range. A color within the limit is drawn in full.

`side` turns a page gutter into a margin and a fade, or `None` when there is no room. `reading_surface` lays out the result: a margin strip, a fade, the column, a fade, a margin strip. A page gets no sides when the backdrop is turned off, on the graph and settings pages, or while editing.

## Items

- `pub const PANE_FLOOR: f32` — the least opaque the reading pane may be. Every text color of the CodeLore themes is checked at this value; at 0.85 the status colors of the light themes fall below AA.
- `pub const BACKDROP_STRENGTH: f32` — how strongly a shape of the drifting backdrop colors it at its middle. The chrome's opacity is fitted to it, so it is kept here; `backdrop` reads it from here, and asks this module how strong its sky may be behind the chrome (`sky_behind_chrome`), so the two modules need each other in one direction only.
- `pub(crate) const CHROME_MATCHED_FLOOR: f32` — chrome opacity when the backdrop is known to be on the theme's side: a dark theme on a dark system, or light on light.
- `pub(crate) const MARGIN_MATCHED: f32` — margin opacity when the backdrop is on the theme's side. A margin holds no text, so this is a matter of taste, not of contrast; chosen by eye on 2026-11-24. On the other side the margin takes the chrome's opacity: a dark page on clear light glass looks like a hole.
- `pub(crate) const CHROME_TINT: f32` — share of the primary color mixed into every chrome surface.
- `pub const PANE_TINT: f32` — share of the primary color mixed into the reading pane, as much as the chrome so that the page and its frame read as one surface.
- `pub(crate) fn matched_backdrop(system_dark: bool) -> [Rgb; 2]` — what can be behind the chrome when the system is in the theme's mode: Mica, with the drifting backdrop over it. The drifting shapes are theme colors at `BACKDROP_STRENGTH`; taking them as pure white on a dark system and pure black on a light one bounds any color they can be.
- `pub struct Levels` — opacity of the two kinds of surface, from 0 (clear) to 1 (solid).
- `fn rgb(color: Hsla) -> Rgb` — private function, returns `Rgb`; called by `Levels::for_window`, `chrome_surface`, `sky_behind_chrome`, `texts`.
- `sky_behind_chrome` — the share of its strength at which each of the sky's `colors` may be drawn behind the chrome of this window, from 0 (not at all) to 1. `strongest` is the opacity of the strongest thing drawn there. The chrome's opacity is fitted to the drifting shapes alone, and for some themes exactly: nothing lighter may come behind it on a dark system. A sky color that is darker than that limit costs the text nothing and is drawn in full; a lighter one is drawn as weakly as the weakest text needs.
- `sky_share` — the largest share of `strongest` at which `color` may be painted over a backdrop between the two in `behind`, such that every color in `texts` stays readable on `surface` at `alpha` over it. In twentieths.
- `pub fn tint(surface: Hsla, primary: Hsla, share: f32) -> Hsla` — `surface` with `share` of `primary` mixed in.
- `pub fn tinted(surface: Hsla, cx: &App) -> Hsla` — A chrome surface: `surface` tinted toward the active theme's primary color. Pass the result to `Levels::chrome`.
- `pub fn tinted_pane(surface: Hsla, cx: &App) -> Hsla` — the reading pane's surface: `surface` tinted toward the active theme's primary color. Pass the result to `Levels::pane`.
- `pub struct Side` — the clear side of a reading pane: a margin, and the fade from it to the reading column. In design units.
- `pub fn side(gutter: f32) -> Option<Side>` — the clear side beside a reading column whose text starts `gutter` in from the pane's sides; `None` when there is no room for one. A wide gutter gets the full fade and a margin of what is left; a narrower one gets a shorter fade and keeps most of its width clear, so that the sky does not go out when a pane opens.
- `pub fn reading_surface(levels: Levels, side: Side, cx: &App) -> Div` — the surface of a reading pane: a clear `side` (from `side`) at each edge, margin then fade, and the column at the pane's opacity between them. Lay it under the page, filling the pane.
- `pub fn lend(host: &mut gpui_mui::Host)` — lend the `mui` controls the glass: a card as dense as the reading pane of the frame being drawn, chrome and borders tinted, and the hairline.
- `pub fn tinted_border(cx: &App) -> Hsla` — the theme's border, pulled toward its primary color.
- `pub fn hairline(cx: &App) -> Div` — A one-pixel strip across the top of a surface that starts in the primary color and fades out to the right. One pixel of the screen at every zoom, as a border is.

And 12 more items.

## Used by

- [[codelore-app]] — from `AppView`, `assemble`, `body`, `details`
- [[Backdrop Module]] — from `shapes`, `sky`
- [[Render Module (app)]] — from `title_bar`
- [[Reading Module]] — from `style`
- [[Standard Module]] — from `nudge_texts`

## Tested by

12 tests inline in `crates/codelore-app/src/glass.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app glass::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests hold the numbers that make the glass look right and stay readable. The default dark and light themes, and every bundled theme, get the clearest glass on a matching system: pane at `PANE_FLOOR`, chrome at `CHROME_MATCHED_FLOOR`, margin at `MARGIN_MATCHED`. On a mismatched system the chrome is at least `CHROME_FLOOR`. The chrome is never denser than the pane, the margin follows the chrome on the other side, and a theme with weak text gets denser glass than a strong one. A tinted surface moves toward the primary color and stays opaque.

For the sky, the tests check that every bundled text stays readable behind the chrome at the share `sky_share` returns, and that on a dark theme a sky color no lighter than the backdrop is drawn in full while white must give way. `side` is tested for a wide gutter, a narrow one, the point where the fade starts to shrink, and a gutter too narrow for any side.

Not tested: `Levels::for_window` and `sky_behind_chrome` with a real window and system mode, `reading_surface`, `lend` and `hairline`. These need a window or the app's globals, so how they look is checked by eye.

## Gotchas

- Chrome is never denser than the pane, by design. A test checks it for both modes.
- When the system mode and the theme mode differ, the margin copies the chrome. A dark page on clear light glass looks like a hole.
- A window capture cannot see Mica. Set `CODELORE_BACKDROP=#RRGGBB` (the old `CODEWIKI_BACKDROP` is still read) and the [[Backdrop Module]] paints that solid color under everything, so a capture shows what each surface lets through. That check lives in the backdrop's own file, not here.
- Margin and fade sizes are design units. Draw them through the zoom `px`, not raw pixels. `hairline` is the exception: it stays one screen pixel at every zoom.
- A test requires every bundled theme to reach the clearest glass on a matching system. A new theme with weak text would get denser glass and look like another app.
- `matched_backdrop` assumes the drifting shapes can be as bright as white on a dark system, or as dark as black on a light one, at `BACKDROP_STRENGTH`. A stronger backdrop makes the chrome denser. A compile-time assert caps it at 0.3.
- `BACKDROP_STRENGTH` lives here, not in the backdrop, so the two modules depend on each other in one direction only.
- `side` returns `None` when the room (gutter minus the 12 unit column inset) is under 48. A narrow side gets a shorter fade (at most 40 percent of it) so most of it stays clear margin.

## See also

- [[_index]]
- [[codelore-app]]
