---
tags: [core, codewiki-app]
---

# Camera

> Maps world coordinates to the view.

## What it does

`Camera` is the view onto the graph page. The graph's nodes live in world coordinates; the screen shows a window onto that space. A camera has a `zoom` (screen pixels per world unit) and a point `(cx, cy)`, the world point shown at the centre of the view. It converts both ways between world and screen coordinates, pans, and zooms around the pointer. The diagram viewer uses the same type.

## Source

- `crates/codewiki-app/src/graph.rs` — definition of `Camera`

## How it works

`AppView::graph_view` calls `fit` when a graph arrives. `fit` finds the bounding box of every node, centres the camera on it, and picks the zoom so the box fills 90% of the view in the tighter direction. A graph with no nodes gets zoom 1 at the origin. The span is at least 1, so a single node does not divide by zero.

`to_screen` puts the world point at `(x, y)` on the screen relative to the view's centre, scaled by the zoom. `to_world` is its inverse; the graph uses it to pick the node under the pointer.

`pan` takes a screen distance and moves the centre by the opposite world distance (the distance divided by the zoom), so the picture follows the hand at every zoom level.

`zoom_at` first finds the world point under the pointer, multiplies the zoom by `factor`, then moves the centre so that the same world point is still under the pointer. That is what makes wheel zoom feel anchored to the cursor.

## Items

Declared as `pub struct Camera`.

Members:

- `pub fn fit(data: &GraphData, width: f32, height: f32) -> Self` — show the whole graph with a small margin.
- `pub fn to_screen(self, x: f32, y: f32, width: f32, height: f32) -> (f32, f32)` — public method, returns `(f32, f32)`.
- `pub fn to_world(self, sx: f32, sy: f32, width: f32, height: f32) -> (f32, f32)` — public method, returns `(f32, f32)`; called by `Camera::zoom_at`.
- `pub fn pan(&mut self, dx: f32, dy: f32)` — move the view by a screen-space distance.
- `pub fn zoom_at(&mut self, sx: f32, sy: f32, factor: f32, width: f32, height: f32)` — zoom by `factor`, keeping the world point under `(sx, sy)` in place.

## Depends on

- [[Graph Module (codewiki-app)]] — uses `GraphData`, `MAX_ZOOM`, `MIN_ZOOM`

## Used by

- [[Diagram View Module]] — from `actual`, `clamp`, `fit`, `frame`
- [[codewiki-app]] — from `AppView`, `DiagramViewer`, `diagram_viewer_view`, `graph_view`
- [[Graph Module (codewiki-app)]] — from `density_cells`, `pick`, `visible_edges`, `visible_nodes`

## Gotchas

- The zoom is clamped to `MIN_ZOOM` (0.005) and `MAX_ZOOM` (40) both in `fit` and in `zoom_at`. A graph that spans a huge area is not fitted exactly; it stops at the lower limit.
- `width` and `height` are passed in on each call. The camera does not store the view's size, so a caller must use the same size for `to_screen` and `to_world`, or the picture jumps.
- `fit` ignores edges and node radii, only node positions, so a node at the edge may be partly cut by the 10% margin on a small view.
- `Camera` is `Copy`. Changing a copy does nothing to the one the view keeps.

## See also

- [[_index]]
- [[Graph Module (codewiki-app)]]
