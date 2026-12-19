---
tags: [core, cw-mermaid]
---

# Palette

> Diagram palette.

## What it does

Says which colour theme a diagram is drawn in: `Light` or `Dark`. The caller picks the one that matches the surface the picture will sit on, so a diagram does not show dark text on a dark page.

## Source

- `crates/cw-mermaid/src/lib.rs` — definition of `Palette`

## How it works

`render_png`, `render_png_scaled` and `render_png_drawn` take a `Palette`. Before drawing, `render_png_scaled` repairs the source with `lenient` and applies the palette with `themed`.

For `Light`, the source is left as it is: Mermaid 12 draws light in its "redux-color" theme by default. For `Dark`, `themed` puts Mermaid's own `init` directive with the "redux-dark-color" theme in front of the source. That theme is the dark twin of the default one, so font and shapes stay the same.

Both palettes are drawn on a clear canvas: `render_png_scaled` sets the SVG background to fully transparent, so the surface of the note shows around the shapes and a dark diagram has no plate behind it. The theme's own background is kept in the theme, because its line colours derive from it.

`render_png_drawn` also passes the palette on to `natural_size`, which measures the diagram from its SVG as drawn in that palette, so the size it reports matches the picture. `render_svg` takes no palette. It always draws the default light theme.

## Items

Declared as `pub enum Palette`.

## Used by

- [[cw-mermaid]] — from `natural_size`, `render_png`, `render_png_drawn`, `render_png_scaled`
- [[Diagrams Module]] — from `Key`, `lookup`
- [[codelore-app]] — from `AppView`

## Tested by

9 tests inline in `crates/cw-mermaid/src/lib.rs`.

```sh
cargo test -p cw-mermaid --lib
```

## What the tests protect

For a flowchart, a sequence diagram and a state diagram, the dark PNG differs from the light PNG, so the palette is applied and not ignored. A further test holds that both palettes give a clear canvas (the first pixel is fully transparent), that the dark picture has the same size as the light one (the labels keep their font), and that a middle row of the dark picture has about as many drawn pixels as the light one, within a tenth. So a dark diagram that lost its shapes or its lines would fail.

The tests of scaling and of the picture size limit run each large diagram in both palettes and check that the reported scale matches the pixels drawn. The bad-input tests use the palette only as a required argument.

What they leave unprotected: no test checks the actual colours, so a dark drawing that is hard to read would pass. The rule that a source with its own directive keeps its own theme is not tested, nor is the text that `themed` puts in front. `themed` has no direct test.

## Gotchas

- If the source already starts with a `%%{` directive, `themed` leaves it alone, even for `Dark`. The diagram's own theme wins.
- Only the first non-blank text is checked. A directive placed later in the source does not stop the dark one from being added.
- The palette only changes PNG output. SVG output has no palette, so `render_svg` is always light.
- The canvas is clear in both palettes, so a dark PNG shown on a light surface looks wrong: pick the palette that matches the surface.
- The palette sets Mermaid's theme only. The layout does not depend on it: `renderer` lays every diagram out with Dagre, for both palettes.

## See also

- [[_index]]
- [[cw-mermaid]]
