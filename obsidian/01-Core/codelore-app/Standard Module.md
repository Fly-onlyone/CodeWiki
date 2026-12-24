---
tags: [core, codelore-app, module]
---

# Standard Module

> Standard levels for a theme the app did not ship.

## What it does

Themes come from many authors and sit at very different levels: some are near black with a dark accent, some sit on a light gray with a pastel one. Under the app's glass that spread shows as themes that are far too dark or too bright, with text that cannot be read.

A bundled theme was written for this app and is drawn as its file has it. Any other theme, which is one of the user's own, is redrawn on the reference families' levels. The reference families are the four bundled ones that come dark and light: GitHub, Everforest, Solarized and Ayu. Each color role takes the lightness and saturation the reference themes of the same mode give it, in the theme's own hue. Code syntax colors stay as the author made them.

A bundled theme has three brand hues: primary, secondary and tertiary. A foreign theme seldom names more than one, so the other two are found among the colors it does name, or set beside the primary hue on the color wheel.

The levels are read from the reference theme files themselves (`REFERENCE` in [[Bundled Themes Module]]), and the bundled names come from the list there, apart from this module and [[Themes Module]], so that neither has to depend on the other. Text colors are then nudged until they keep the contrast that [[Glass Module]] and the theme tests ask of the bundled themes. The contrast math (`gpui_mui::contrast`, imported in `main`) comes from the published `gpui-mui` crate, which has its own repository; the pane floor `PANE_FLOOR` is the app's own, in `glass.rs`.

## Source

- `crates/codelore-app/src/standard.rs` — module `codelore_app::standard`

## How it works

At first use the module builds a `Reference` with `Reference::from_json` from the four reference files. For each color key and each mode (light, dark), it averages the OKLCH lightness, chroma, hue and alpha over every theme of that mode. OKLCH is a color space where lightness is even to the eye, so levels can be compared fairly. Hues are averaged as angles, weighted by chroma.

`standardize` then handles one theme. A bundled name, or a theme whose colors cannot be parsed, comes back unchanged. For any other theme, `standard_colors` goes through the table of 59 color keys. Each key has a role. Neutrals (surfaces, borders, plain text) take the theme's primary hue. Primary, secondary and tertiary keys take those brand hues. Own keys (status, palette) keep their own hue. On-fill keys are white or the page background, whichever has more contrast on the fill.

`brand_hues` finds the three hues. The primary is the first chromatic color among primary background, link, ring and info. The secondary is the link when it sits far enough from the primary, else a spare palette hue near 40 degrees away, else that aim itself. The tertiary is the theme's own sidebar primary if far enough, else the best spare hue, else the farthest of four fixed aims.

`nudge_texts` then moves text and icon lightness step by step (0.005) away from the page until the contrast holds on every surface it is drawn on: AA for text, 3:1 for icons. The surfaces are checked at the glass floors (`PANE_FLOOR` and the chrome floor from `glass`). `readable_on` does the same for one color. Link hover, link active and tab text copy their leader's final color. Finally `editor_colors` sets the editor part of the highlight section.

## Items

- `enum Role` — what a color key is for, which decides the hue it is drawn in.
- `pub(crate) const MIN_CHROMA: f64` — A hue is only taken from a color with at least this much chroma; below it the color reads as gray and its hue is noise.
- `pub(crate) const SECONDARY_APART: (f64, f64)` — how far, in degrees of hue, a secondary color sits from the primary one: near enough to go with it, far enough to be told from it.
- `pub(crate) const TERTIARY_APART: f64` — the least a tertiary color sits from the primary one.
- `pub(crate) const BRAND_APART: f64` — the least the secondary and tertiary colors sit from each other.
- `struct Level` — one color key's level in the reference themes: mean OKLCH lightness and chroma, mean hue (used when a theme has no hue of its own for the key), and mean alpha.
- `pub fn standardize(config: &ThemeConfig) -> ThemeConfig` — `config` on the reference themes' levels. The bundled themes, and any theme whose colors cannot be read, are returned unchanged.
- `pub(crate) fn hue_apart(a: f64, b: f64) -> f64` — the distance between two hues, in degrees, the short way round.
- `fn brand_hues(own: impl Fn(&str) -> Option<[f64; 3]>) -> [Option<f64>; 3]` — the hues of a theme's primary, secondary and tertiary colors, given the chromatic colors it names. All are `None` for a theme with no hue at all, which stays gray. The secondary hue is the theme's link, when that is not its primary color again; else whichever spare hue sits nearest to `SECONDARY_AIM` from the primary; else that aim itself. The tertiary hue is the theme's own, when it is far enough away; else the spare hue farthest from the other two; else the one of `TERTIARY_AIMS` farthest from the other two.
- `standard_colors` — the standard color of every role key, from the theme's own `colors`.
- `fn nudge_texts(out: &mut HashMap<&'static str, (Rgb, f32)>, dark: bool)` — move each text and icon color's lightness, away from the page, until it reads on every surface it is drawn on.
- `pub fn readable_on(color: Rgb, surface: Rgb, dark: bool, target: f32) -> Rgb` — `color` moved in lightness, away from `surface`, until the two are `target` apart in contrast. Its hue and chroma are kept as far as sRGB allows. On a dark surface the color gets lighter, on a light one darker.
- `fn editor_colors(config: &ThemeConfig, new: &HashMap<&'static str, (Rgb, f32)>) -> Option<Value>` — the theme's highlight section with its editor colors set from the standard ones, or `None` when the theme has no highlight section.
- `fn hex(rgb: Rgb, alpha: f32) -> String` — private function, returns `String`; called by `editor_colors`, `standardize`.
- `fn to_linear(c: f64) -> f64` — private function, returns `f64`; called by `to_oklch`.
- `fn to_gamma(c: f64) -> f64` — private function, returns `f64`; called by `from_oklch`.
- `pub(crate) fn to_oklch(rgb: Rgb) -> [f64; 3]` — sRGB to OKLCH: lightness 0–1, chroma, hue in degrees. Björn Ottosson's OKLab matrices.
- `fn linear_from_oklch(l: f64, c: f64, h: f64) -> [f64; 3]` — OKLCH to linear sRGB, which may fall outside 0–1.
- `fn max_chroma(l: f64, h: f64) -> f64` — the most chroma a color of lightness `l` and hue `h` can have in sRGB.
- `fn from_oklch(l: f64, c: f64, h: f64, gamut: f64) -> Rgb` — the sRGB color at OKLCH `l`, `c`, `h`, with the chroma held to `gamut` of what sRGB allows there. Channels are rounded to 8 bits, so contrast is checked on exactly the color that is written out.

And 15 more items.

## Depends on

- [[Glass Module]] — uses `CHROME_MATCHED_FLOOR`, `CHROME_TINT`, `PANE_FLOOR`, `PANE_TINT`
- [[Bundled Themes Module]] — uses `BUNDLED_NAMES`, `REFERENCE`

## Used by

- [[Themes Module]] — from `apply`, `glyph_tint`, `init`

## Tested by

8 tests inline in `crates/codelore-app/src/standard.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/doc_view/tests.rs`

```sh
cargo test -p codelore-app standard::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app doc_view::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/standard.rs` run the real bundled theme files and a set of five hand-written foreign themes, each hard in its own way: an accent too dark to read, a pastel light theme, no hue at all, base colors only, and a link in the accent's own color. They hold:

- A bundled theme sets exactly the role keys, and no key is listed twice. So no color of a bundled theme falls to the kit's fallbacks.
- Bundled themes come back from `standardize` unchanged.
- Every bundled and every foreign theme, once standardized, meets the contrast rules: the text keys at AA on the page, a card and the tinted page; icon colors, the link and the sidebar accent at 3:1 on the page and the sidebar. A foreign theme's page sits at the reference lightness.
- A foreign theme with one accent gets three hues that stand apart by the limits in the constants. A theme with no hue stays gray.
- `brand_hues` takes the hues a theme names, sets the others beside the primary, skips a link that repeats the primary, and keeps the tertiary clear of a link in its way.
- `readable_on` moves a color just far enough, keeps its hue, and leaves a color that already stands out as it is.
- OKLCH converts to sRGB and back within one step of 8 bits.
- A dark red accent keeps its hue and gets a readable link.

The tests in `crates/codelore-app/src/app/tests.rs` and `crates/codelore-app/src/doc_view/tests.rs` check nothing about theme colors.

Unprotected: exact color values (the tests check rules, so a visible shift in look that keeps the rules passes), `editor_colors`, the follower keys, the on-fill choice of white or background, the reference averaging itself, and the alpha of redrawn colors.

## Gotchas

- Only themes not in the bundled name list are changed. Adding a theme file to the bundle means it is drawn as written.
- A hue is read only from a color with chroma of at least 0.03. A grayer color counts as having no hue, and a theme with no hue at all stays gray.
- Colors are rounded to 8 bits inside `from_oklch`, so contrast is checked on exactly the color that is written out.
- Neutrals are held to 0.8 of the sRGB edge, accents and status colors to 0.95, so no channel is pinned on a surface.
- The levels are the mean of the four reference files (GitHub, Everforest, Solarized, Ayu). Changing one of them changes how every user theme is redrawn. Dracula, Nord, Gruvbox and Rose Pine are dark only and are not part of the mean.
- Lowering `PANE_FLOOR` in `crates/codelore-app/src/glass.rs` changes the nudge here too: a lower floor asks more of every user theme's text.
- A test redraws every theme through `standardize` and checks the bundled rules still hold once standardized.
- The OKLab matrices are Bjorn Ottosson's. Do not retune them by eye.

## See also

- [[_index]]
- [[codelore-app]]
