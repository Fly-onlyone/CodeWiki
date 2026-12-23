---
tags: [core, codelore-app, module]
---

# Graph Module (codelore-app)

> Geometry of the dependency graph view.

## What it does

This is the math behind the dependency graph view in CodeLore's desktop app. The backend lays the nodes out and sends their positions. This module turns those world positions into screen positions with its `Camera` struct, chooses what is worth drawing at the current zoom, and finds the node under the mouse. It holds no UI types, so plain unit tests cover it. [[Diagram View Module]] reuses `Camera` for the diagram viewer.

It has to stay fast on graphs of many thousands of nodes. So it caps what it draws: a limited number of edges, a few labels, and density cells when too many nodes are in view.

## Source

- `crates/codelore-app/src/graph.rs` — module `codelore_app::graph`

## How it works

`AppView::open_graph` builds a `GraphData` from the backend's JSON with `from_json`, or from `stress`, a synthetic clustered graph used to measure drawing speed. Both call `new`, which finds the largest rank.

On each frame `AppView::graph_view` uses a Camera. `Camera::fit` frames the whole graph with a 10 percent margin the first time. `to_screen` and `to_world` convert between the two spaces, `pan` moves by a screen distance, and `zoom_at` zooms while keeping the point under the cursor fixed.

Then the draw step chooses what to draw. `visible_nodes` keeps nodes inside the view plus a small margin. If more than `DETAIL_LIMIT` (2000) are in view, `density_cells` bins them into square cells and draws those instead. Each cell takes the cluster of its highest-ranked node, so important symbols keep their color. `visible_edges` keeps edges with an end in view and samples them evenly down to a limit. `radius` sizes a node from its rank, and `pick` finds the nearest node under the cursor, using the same radius plus 4 pixels.

Labels take three steps. `label_candidates` picks the top-ranked visible nodes. `label_box` puts each label right of its node, past the node's edge by `LABEL_GAP`, centred on it, with `LABEL_PAD` on each side of the text. `label_width` estimates the text width from the characters, since the view does not measure text. `place_labels` walks the candidates in rank order and keeps one unless its box overlaps a kept label, up to a limit. It runs again on every pan and zoom.

## Items

- `pub struct GraphNode` — public struct; used by `GraphData`, `GraphData::from_json`, `GraphData::new`, `GraphData::stress`.
- `pub struct GraphData` — public struct; used by `AppView`, `Camera::fit`, `density_cells`, `label_candidates` and 4 more.
- `pub struct Camera` — maps world coordinates to the view. `(cx, cy)` is the world point shown at the centre of the view.
- `pub const MIN_ZOOM: f32` — public constant; used by `Camera::fit`, `Camera::zoom_at`.
- `pub const MAX_ZOOM: f32` — public constant; used by `Camera::fit`, `Camera::zoom_at`.
- `pub fn radius(rank: f32, max_rank: f32, zoom: f32) -> f32` — drawn radius of a node: more depended-upon nodes are larger, and nodes grow a little when zoomed in.
- `pick` — index of the node under the cursor, preferring the nearest.
- `visible_nodes` — screen positions of the nodes inside the view, with their index.
- `visible_edges` — edges worth drawing: at least one end in view, capped at `limit` by even sampling so a dense view stays fast and still shows overall structure.
- `pub const DETAIL_LIMIT: usize` — above this many nodes in view, the view draws density cells instead of every node. Drawing cost then depends on the view size, not the graph size.
- `pub struct Cell` — one overview cell: screen position of its corner, the cluster most of its nodes belong to, and how many nodes it holds.
- `pub fn cell_size(width: f32, height: f32) -> f32` — side of an overview cell for a view of this size.
- `pub fn density_cells(data: &GraphData, camera: &Camera, width: f32, height: f32) -> Vec<Cell>` — bin the nodes in view into square screen cells. Each cell takes the cluster of its highest-ranked node, so important symbols keep their color.
- `label_candidates` — indexes of the highest-ranked visible nodes, for labels.
- `pub const LABEL_GAP: f32` — the room between a node's drawn edge and its label, in screen pixels.
- `pub const LABEL_HEIGHT: f32` — height of one label line (`text_xs`: 12 px text on a 16 px line).
- `pub const LABEL_PAD: f32` — the room a label's backing keeps on each side of its text. The backing keeps the name readable over other nodes and edges: light text on a bright node lost a letter ("Key" over its cluster, VM test 2026-12-17).
- `pub fn label_box(x: f32, y: f32, radius: f32, width: f32) -> [f32; 4]` — the box of the label of a node at (`x`, `y`), drawn `radius` wide, whose name is `width` wide: right of the node, past its edge, and centred on it, as left, top, right and bottom in screen pixels.
- `pub fn label_width(name: &str) -> f32` — width of a label's text in pixels. The view does not measure text, so this estimates from the character count at the 12 px label size: capitals, digits and underscores run wider than lower-case letters.
- `place_labels` — picks the labels to draw so that no two overlap. `candidates` come in rank order, most important first, as a node and its place on screen; `label_box` gives the box of a node's label there (see `label_box`). Each is kept unless its box would overlap a label already kept, so the busiest nodes keep their names. At most `limit` labels are kept, each with its box. The positions are screen pixels after the camera transform, so the check runs again on every pan and zoom.

And 1 more item.

## Used by

- [[codelore-app]] — from `AppView`, `DiagramViewer`, `diagram_header`, `diagram_stage`
- [[Diagram View Module]] — from `actual`, `clamp`, `fit`, `frame`
- [[Graph View Module]] — from `paint_graph`

## Tested by

12 tests inline in `crates/codelore-app/src/graph.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app graph::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests are unit tests inside `crates/codelore-app/src/graph.rs`. They need no window: they build small graphs from JSON, and large synthetic ones from `GraphData::stress`.

They hold these promises:

- `from_json` drops an edge that points at a missing node and an edge from a node to itself, and keeps the largest rank.
- `Camera::fit` shows every node, and `visible_nodes` then returns all of them.
- The conversions, `pan` and `zoom_at` behave as Camera promises.
- `pick` returns the nearest node near a click and nothing in empty space.
- `visible_edges` returns exactly the limit on a large graph and nothing for a limit of zero. `visible_nodes` drops most nodes when the view is zoomed in. `label_candidates` returns the highest-ranked nodes first.
- `place_labels` drops a label that would overlap a higher-ranked one, keeps a far one, and never keeps more than the limit. A wider name gets a larger `label_width`. `label_box` starts past the node's edge and is centred on the node.
- `density_cells` stays within a bound set by the view size, not the graph size, and counts every node inside the view once.
- A node with more rank, or a higher zoom, gets a larger `radius`.

What they leave unprotected: `from_json` on missing or wrongly typed fields, `cell_size` at its lower limit of 6, which community a cell takes, and the exact result of the even sampling in `visible_edges`. The test of the cell bound uses a loose limit, so a small change in the cell count passes unnoticed. `place_labels` is tested with a fixed box size, not with real names, and the gap between boxes has no check of its own. No test checks that `pick` and the drawing use the same radius.

## Gotchas

- `from_json` is forgiving. A missing or wrong field becomes an empty string or zero, and an edge whose index is out of range, or that links a node to itself, is dropped without a message.
- Because of that, the edge count shown can differ from the backend's.
- Zoom is clamped between `MIN_ZOOM` and `MAX_ZOOM`, both in `Camera::fit` and in `zoom_at`.
- `visible_edges` with a limit of zero returns nothing. Over the limit it samples by even steps, so it shows overall shape, not every edge.
- `Camera::fit` on an empty graph returns zoom 1 at the origin.
- `max_rank` is never below a tiny positive value, so `radius` cannot divide by zero.

## See also

- [[_index]]
- [[codelore-app]]
