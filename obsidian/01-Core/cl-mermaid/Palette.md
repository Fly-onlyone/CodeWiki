---
tags: [core, cl-mermaid]
---

# Palette

> Diagram palette.

## What it does

Says which colour theme a diagram is drawn in: `Light` or `Dark`. The caller picks the one that matches the surface the picture will sit on, so a diagram does not show dark text on a dark page.

## Source

- `crates/cl-mermaid/src/lib.rs` — definition of `Palette`

## How it works

`render_png`, `render_png_scaled` and `render_png_drawn` take a `Palette`. Before drawing, `render_png_scaled` repairs the source with `lenient` and applies the palette with `themed`.

For `Light`, the source is left as it is: Mermaid 12 draws light in its "redux-color" theme by default. For `Dark`, `themed` puts Mermaid's own `init` directive in front of the source. It names the "redux-dark-color" theme, so font and shapes stay the same, and it adds the table `DARK_VARIABLES` as `themeVariables`. The theme's own nodes are near black with a white border, which sits hard on the app's surfaces. The table gives a node a faint translucent lift of whatever shows through, a soft blue-grey border, light text, and quiet edges. It covers flowchart, state and sequence diagrams.

Both palettes are drawn on a clear canvas: `render_png_scaled` sets the SVG background to fully transparent, so the surface of the note shows around the shapes and a dark diagram has no plate behind it. The theme's own background stays in the theme, because its line colours derive from it.

`render_png_drawn` also passes the palette on to `natural_size`, which measures the diagram from its SVG as drawn in that palette, so the size it reports matches the picture. `render_svg` takes no palette. It always draws the default light theme.

## Items

Declared as `pub enum Palette`.

## Used by

- [[cl-mermaid]] — from `natural_size`, `render_png`, `render_png_drawn`, `render_png_scaled`
- [[Diagrams Module]] — from `Key`, `lookup`
- [[codelore-app]] — from `AppView`

## Tested by

11 tests inline in `crates/cl-mermaid/src/lib.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p cl-mermaid --lib
cargo test -p codelore-app app::tests::
```

## What the tests protect

The dark palette is checked in the SVG's own style rules: node fill and border are the table's values, not black or white, for a flowchart and for a state diagram, while the light palette keeps the theme's colours. The light palette and a source that carries its own `%%{` directive are returned unchanged, and every variable name in the table appears once, so the directive stays valid JSON.

For a flowchart, a sequence diagram and a state diagram, the dark PNG differs from the light one. Both palettes give a clear canvas (the first pixel is fully transparent), the dark picture has the same size as the light one, and a middle row has about as many drawn pixels in both, within a tenth. The scaling tests run large diagrams in both palettes.

The app's view tests in `crates/codelore-app/src/app/tests.rs` reach this type only through the app around it. None of them draws a diagram or checks which palette the app picks.

Unprotected: the sequence-diagram variables are not checked in the SVG, and no test judges how readable the dark drawing is on a real surface.

## Gotchas

- If the source already starts with a `%%{` directive, `themed` leaves it alone, even for `Dark`. The diagram's own theme wins.
- Only the first non-blank text is checked. A directive placed later in the source does not stop the dark one from being added.
- The palette only changes PNG output. SVG output has no palette, so `render_svg` is always light.
- The canvas is clear in both palettes, so a dark PNG shown on a light surface looks wrong: pick the palette that matches the surface.
- The dark node fill is translucent (`#ffffff14`) on purpose. Replace it with an opaque colour and the plate comes back.
- A variable name must not appear twice in `DARK_VARIABLES`; a test holds that.
- The palette sets Mermaid's theme only. The layout does not depend on it: `renderer` lays every diagram out with Dagre, for both palettes.

## See also

- [[_index]]
- [[cl-mermaid]]
