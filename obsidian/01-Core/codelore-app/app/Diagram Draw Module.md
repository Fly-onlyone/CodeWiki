---
tags: [core, codelore-app, module]
---

# Diagram Draw Module

> Module `codelore_app::app::diagram_draw` defining 1 items, including `diagram_block`.

## What it does

Notes can hold Mermaid diagrams. This module draws them in the app: it turns the diagram source into a picture off the UI thread, keeps the pictures in a store, and shows each one in the page at the right size. A click on a picture opens the diagram viewer.

## Source

- `crates/codelore-app/src/app/diagram_draw.rs` — module `codelore_app::app::diagram_draw`

## How it works

`prepare_page` builds the Markdown for the current note. For each diagram fence it asks the store for a picture at the current scale. A ready picture becomes an image in the page. A picture that is still being drawn leaves a line in its place, or a picture of another scale stands in so the page does not jump. A diagram that cannot be drawn stays as source text.

`draw_queued_diagrams` takes the jobs the store holds and draws them on the background executor with `cl_mermaid::render_png_drawn`. The result is decoded once into image data, so the app can drop it from GPUI's atlas later. When the jobs finish, the view stores each picture, calls `prepare_page` again and notifies. A decode error is logged without the diagram's text and marks the job failed.

`diagram_block` is the element for one picture. It shows the picture at its size in diagram units times the zoom, never wider than the column, and a click calls `open_diagram`.

`settle_diagrams`, `release_dropped_diagrams` and `retire_viewer_pictures` free pictures the store let go of, after the viewer's fade ends or after the next frame.

## Items

- `diagram_block` — A drawn diagram of a note, as wide as its labels need to read like the text around it and no wider than the column. GPUI shows a picture pixel for pixel, so the picture is shown at its size in diagram units (its pixels over the pixels per unit it has), times the zoom. A click opens it in the viewer.

## Depends on

- [[codelore-app]] — uses `AppView`
- [[Diagram View Module]] — uses `units`
- [[Diagrams Module]] — uses `Picture`

## Used by

- [[codelore-app]] — from `page_content`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The app's test file reaches this module in the dependency graph, but it has no check of its own for it. No test there builds a page with a diagram, draws one, or releases a picture.

So these could break without this file noticing: the line left in place of a diagram still being drawn, the stand-in picture of another scale, the fall back to source text, the handling of a picture that will not decode, the release of pictures from GPUI's atlas, and the size a picture is shown at.

## Gotchas

- GPUI shows a picture pixel for pixel, so the width comes from the picture's pixels over its pixels per unit. Using the raw pixel size would draw it too large on a sharp screen.
- A painted picture keeps its texture and its decoded copy (up to 64 MB) until `drop_image` is called. A picture that is let go but never released leaks memory.
- Drawing takes seconds in a debug build, and the first one in a session reads every installed font.
- A source that cannot be drawn at all (`render_png_drawn` fails) is kept as source text for good. A picture that draws but does not decode is logged without the diagram's text and marked failed.

## See also

- [[_index]]
- [[codelore-app]]
