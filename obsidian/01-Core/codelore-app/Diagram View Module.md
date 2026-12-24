---
tags: [core, codelore-app, module]
---

# Diagram View Module

> Where an enlarged diagram sits in the diagram viewer.

## What it does

A note narrows a wide diagram to the width of its column, and the labels become too small to read. A click opens the diagram in a viewer over the window, where the wheel zooms and a drag moves it. This module holds the geometry of that viewer: how the diagram is first placed, how far it may be zoomed or dragged, and where it is drawn on the stage. It reuses the `Camera` struct that [[Graph Module (codelore-app)]] defines for the graph view, with one world unit for each pixel of the diagram's natural size. It has no view types, so tests run without a window.

## Source

- `crates/codelore-app/src/diagram_view.rs` — module `codelore_app::diagram_view`

## How it works

The viewer keeps a `Camera` from [[Graph Module (codelore-app)]]. The diagram is the world, one unit per pixel of its natural size, with the origin at its top left corner. The stage is the viewer's area. Every function takes the image size and the stage size and returns or changes the camera.

- `fit` shows the whole diagram inside a margin of 24 units, never larger than its natural size. `actual` shows 100 percent. Both call `placed`, which centres the diagram along an axis it fits in and starts at its beginning along an axis it does not.
- `zoom_by` zooms by a factor between 0.1 and 4.0, keeping the point under the pointer fixed. The wheel gives a factor from `WHEEL` per pixel of travel, the buttons and `+` and `-` use `STEP`.
- `clamp` is called after a drag. It keeps at least 64 units of the diagram in view.
- `frame` returns the diagram's top left corner on the stage and its drawn size.
- `percent` states the zoom. `png_size` reads the width and height from a PNG header, so the viewer can size the diagram without decoding it.
- `units` turns a picture's pixel size into design units, by dividing by the scale the picture was drawn at. The renderer may hold a tall picture to a pixel limit and so draw it at less than the scale asked, so the size comes from the scale actually used.

After a zoom the app draws the diagram again for the viewer. `sharp_scale` picks the scale: `SHARP_SCALE` pixels per unit, or the note's own scale when that is larger. So the viewer never shows a blurrier picture than the note.

## Items

- `pub const MIN_ZOOM: f32` — the smallest and the largest the viewer draws a diagram, as a share of its natural size. Past four times, the picture is only blurred.
- `pub const MAX_ZOOM: f32` — public constant; used by `placed`, `zoom_by`.
- `pub const STEP: f32` — how much one press of a zoom button, or of `+` and `-`, changes the zoom.
- `pub const WHEEL: f32` — the zoom factor of one pixel of wheel travel: a notch of an ordinary wheel is about 60 pixels, which makes a fifth.
- `pub const SHARP_SCALE: f32` — pixels of the picture drawn for each unit of the diagram when the viewer draws it again, so that it stays sharp when enlarged.
- `pub fn sharp_scale(note: f32) -> f32` — the scale the viewer draws a diagram again at, given the scale of the note's picture: never less, or the viewer would show a blurrier picture.
- `const MARGIN: f32` — left free around a diagram that is fitted into the stage.
- `const KEEP: f32` — how much of a diagram stays in view however far it is dragged.
- `pub fn fit(image: (f32, f32), stage: (f32, f32)) -> Camera` — the whole diagram in view, and never larger than its natural size: a small diagram is not blown up.
- `pub fn actual(image: (f32, f32), stage: (f32, f32)) -> Camera` — the diagram at its natural size. What does not fit starts at the top left corner, where a diagram is read from.
- `fn placed(image: (f32, f32), stage: (f32, f32), zoom: f32) -> Camera` — the diagram at `zoom`: centred along an axis it fits in, and from its start along one it does not.
- `pub fn zoom_by(camera: &mut Camera, sx: f32, sy: f32, factor: f32, stage: (f32, f32))` — zoom by `factor` within the viewer's limits, keeping the point of the diagram under `(sx, sy)` in place.
- `pub fn clamp(camera: &mut Camera, image: (f32, f32), stage: (f32, f32))` — bring a diagram that was moved out of the stage back, so that a part of it is always in view to take hold of.
- `pub fn frame(camera: &Camera, image: (f32, f32), stage: (f32, f32)) -> [f32; 4]` — the top left corner of the diagram in the stage, and its drawn size.
- `pub fn percent(camera: &Camera) -> u32` — the zoom as the viewer states it.
- `pub fn units(pixels: (u32, u32), scale: f32) -> (f32, f32)` — the size of a diagram in design units, from the pixels of its picture and the pixels per unit it was drawn with.
- `pub fn png_size(bytes: &[u8]) -> Option<(u32, u32)>` — width and height of a PNG in pixels, read from its header. `None` for anything that is not a PNG with a size.

## Depends on

- [[Graph Module (codelore-app)]] — uses `Camera`, `to_screen`, `to_world`

## Used by

- [[codelore-app]] — from `diagram_header`, `diagram_stage`, `diagram_viewer_view`, `draw_queued_diagrams`
- [[Diagram Draw Module]] — from `diagram_block`

## Tested by

10 tests inline in `crates/codelore-app/src/diagram_view.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app diagram_view::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests that check this module are unit tests inside `crates/codelore-app/src/diagram_view.rs`, using a wide, a small and a stage-sized stand-in size.

They hold these promises:

- `fit` shows a wide diagram whole inside the margin and centres it along the free axis. It never enlarges a small diagram past its natural size.
- `actual` shows 100 percent and starts a wide diagram at its top left.
- `zoom_by` keeps the point under the pointer fixed and stops at both zoom limits.
- After `clamp`, a part of the diagram stays in view however far it was dragged. A diagram already in view is not moved, and a stage too small to hold anything changes nothing and does not panic.
- `sharp_scale` never gives less than the note's scale.
- `units` gives the same size in units whatever scale a picture was drawn at, also for a picture the renderer held to its pixel limit.
- `png_size` reads the size from a real PNG that `cl_mermaid` draws, and returns nothing for a cut header, another format, an empty slice, or a zero size.

The file `crates/codelore-app/src/app/tests.rs` is listed as reaching this code, but it asserts nothing about the viewer's geometry.

Unprotected: the constants `STEP` and `WHEEL` and how the app turns wheel travel into a factor, the sharp redraw itself, and a diagram that overflows the stage downwards. Two tests depend on the renderer, so a renderer change can fail them for a reason outside this module.

## Gotchas

- The limits are 10 percent and 400 percent. Past four times the picture is only blurred.
- `fit` never enlarges a small diagram. It is centred at its natural size.
- `zoom_by` repeats the graph camera's zoom with this view's limits, because the graph's own limits differ.
- When the stage is narrower than the part that must stay in view, `clamp` holds nothing and leaves the centre alone.
- `png_size` returns `None` for anything that is not a PNG with an `IHDR` chunk and a nonzero size.
- A diagram's size in units must come from `units` with the scale the picture was really drawn at. The pixel size alone is wrong for a picture the renderer held to its limit.
- The module has no view types, so tests run without a window.

## See also

- [[_index]]
- [[codelore-app]]
