---
tags: [core, cw-mermaid]
---

# cw-mermaid

> Mermaid diagram rendering for CodeLore.

## What it does

Turns Mermaid diagram text into an image. Notes hold diagrams as Mermaid source; the app needs pictures to show. This crate is the one place that does that work, so the renderer behind it can be swapped without touching callers.

Flowcharts, sequence diagrams and state diagrams work. Any other type returns an error, and the caller shows the source text instead.

## Source

- `crates/cw-mermaid/Cargo.toml` — package manifest
- `crates/cw-mermaid/src/lib.rs` — crate root

## How it works

The entry points all take the source text and return `Result<_, String>`.

- `render_svg` returns an SVG document.
- `render_png` returns PNG bytes at one pixel per diagram unit.
- `render_png_scaled` does the same at a chosen `scale`, for a view that enlarges the picture. The app uses it to redraw a diagram sharper after zoom.
- `render_png_drawn` calls `render_png_scaled` and also reports the scale the picture really has, in a `Drawn`. The renderer holds an image to `MAX_SIDE` pixels a side and `MAX_PIXELS` in all, so a large diagram comes back smaller than asked. When the PNG sits at those limits, `natural_size` reads the diagram's size from the `viewBox` of its SVG and `used_scale` works out the real scale; if the SVG gives no size, the diagram is drawn once at one pixel per unit and measured from the PNG header.

Every path first calls `lenient`. It repairs one common mistake in hand-written flowcharts: a label that is a URL path, such as `Agent[/ws/agent]`. Mermaid reads `[/` as the start of a slanted shape and rejects it. `lenient` quotes such labels. It touches only `flowchart` and `graph` sources.

The PNG paths then call `themed` to apply the [[Palette]]: a dark diagram gets the "redux-dark-color" theme. They also ask for a clear canvas, a fully transparent SVG background, in both palettes, so the note's own surface shows around the shapes. Every path builds its renderer with `renderer()`, which hands the text to the `merman` library (version 0.12) and names the Dagre layout, because Mermaid 12 would pick ELK by default. If the renderer finds no diagram, the error is `no Mermaid diagram detected`.

The manifest turns merman's default features off and names only what is used: SVG, PNG, system fonts, the Dagre layout, and the flowchart, sequence and state diagram kinds.

## Items

Defined at the crate root:

- `fn renderer() -> Renderer` — the renderer, laying graphs out with Dagre as merman did before 0.12. Mermaid 12 picks ELK by default, which needs the `layout-elk` feature and its EPL-2.0 notices in every package; Dagre keeps the diagrams as they were.
- [[Palette]] — diagram palette.
- `fn themed(source: &str, palette: Palette) -> String` — apply a palette with Mermaid's own `init` directive, unless the diagram already carries one.
- `pub fn lenient(source: &str) -> String` — repair a mistake common in hand-written flowcharts: a node label that is a URL path, `Agent[/ws/agent]`. Mermaid reads `[/` as the start of a slanted shape and rejects the diagram when no `/]` or `\]` closes it. Such labels are quoted, `Agent["/ws/agent"]`; real slanted shapes and other diagram types are left alone.
- `pub fn render_svg(source: &str) -> Result<String, String>` — render Mermaid source to an SVG document.
- `fn svg_of(source: &str) -> Result<String, String>` — the SVG of Mermaid source that is ready to render.
- `pub fn render_png(source: &str, palette: Palette) -> Result<Vec<u8>, String>` — render Mermaid source to PNG bytes, one pixel per unit of the diagram.
- `pub fn render_png_scaled(source: &str, palette: Palette, scale: f32) -> Result<Vec<u8>, String>` — `render_png` with `scale` pixels per unit of the diagram, for a view that enlarges it. The renderer holds an image to 4096 pixels a side, so a large diagram comes back smaller than `scale` asks for, in its ratio.
- `pub const MAX_SIDE: u32` — longest side, and most pixels, a picture of the renderer has.
- `pub const MAX_PIXELS: u64` — public constant; used by `render_png_drawn`, `used_scale`.
- `pub fn used_scale(natural: (u32, u32), asked: f32) -> f32` — the pixels per unit a picture really has when `asked` is the scale it was drawn with: the renderer shrinks a picture that would pass `MAX_SIDE` or `MAX_PIXELS`. `natural` is the diagram's size at one pixel per unit.
- `pub struct Drawn` — A drawn diagram and the pixels per unit it has.
- `fn png_size(png: &[u8]) -> Option<(u32, u32)>` — width and height of a PNG, from its header.
- `fn natural_size(source: &str, palette: Palette) -> Option<(u32, u32)>` — the size of a diagram in units, whole units rounded up as the renderer does, from the `viewBox` of the SVG of the source as it is drawn in `palette`.
- `pub fn render_png_drawn(source: &str, palette: Palette, asked: f32) -> Result<Drawn, String>` — `render_png_scaled` with the scale the picture really has. For a picture the renderer held to its limits, the diagram's natural size comes from its SVG, or, when that has none, from drawing it at one pixel per unit.

## Depends on

- [[Palette]] — uses `Palette`

## Used by

- [[codelore-app]] — from `draw_queued_diagrams`, `sharpen_diagram`

## Tested by

9 tests inline in the crate's source files.

```sh
cargo test -p cw-mermaid
```

## What the tests protect

The inline tests run the real renderer, so they also guard the dependency and its feature list in the manifest. If the font feature were dropped, every PNG test would fail.

The promises they hold: a path label such as `Agent[/ws/agent]` is quoted and then draws, while real slanted shapes, already quoted labels and other diagram types are left exactly as written. A flowchart, a sequence diagram and a state diagram each render to an SVG and to a PNG with a valid header, and the dark palette changes the image. The clear canvas is held: the first pixel of both the light and the dark PNG is transparent, the dark picture has the same size as the light one, and a middle row has about as many drawn pixels in both. A PNG at scale 2 has about twice the pixels, within a rounding of two. Bad input (not a diagram, an unclosed label, a pie chart) gives an error and never a panic.

The size limit is held too. `used_scale` gives less than the scale asked for when a picture would pass the side or pixel limit. A long chain of nodes, wide or tall and in both palettes, is drawn within `MAX_SIDE`, and the scale `render_png_drawn` reports matches its pixels to within two. A small diagram keeps the scale asked for.

What they leave unprotected: the colours of the dark theme, how a diagram looks, other flowchart shapes, and the fallback that measures a diagram from a one-pixel drawing when its SVG has no size.

## Gotchas

- The renderer holds a PNG to 4096 pixels a side. A large diagram at a big `scale` comes back smaller than asked, in the same ratio.
- Errors are plain strings, not a typed error.
- `render_svg` has no palette, so it is always light, and it keeps the theme's own background. Only the PNG paths ask for a clear canvas.
- Unsupported kinds, such as a pie chart, are errors. They never panic.
- merman's default features stay off on purpose: they pull in the EPL-2.0 ELK layout. The layout is Dagre, set in `renderer()` and enabled by the `layout-dagre` feature; drop either and graphs are laid out differently or not at all.
- Since merman 0.10, a PNG needs the `system-fonts` feature. Without it every raster render fails with a message that the font catalog has no usable source. Keep it in the manifest when the version is raised.
- The theme name "redux-dark-color" comes from Mermaid 12 as merman ports it; check it still exists when the version is raised.
- The `png` crate is a dev-dependency only: the tests use it to read pixels back. The shipped code reads just the size from the PNG header.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
