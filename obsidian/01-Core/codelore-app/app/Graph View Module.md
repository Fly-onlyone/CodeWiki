---
tags: [core, codelore-app, module]
---

# Graph View Module

> Module `codelore_app::app::graph_view` defining 1 items, including `paint_graph`.

## What it does

This file draws the dependency graph page of the app: a canvas of nodes and edges that you can pan with a drag, zoom with the wheel, and click to open a symbol. Labels and a small status chip sit on top. It must stay fast on graphs of tens of thousands of nodes.

## Source

- `crates/codelore-app/src/app/graph_view.rs` — module `codelore_app::app::graph_view`

## How it works

`graph_view` builds the page. The first frame has no bounds yet, so it estimates the size from the window, then fits a camera to the data with `Camera::fit`. It picks the visible nodes and takes the 80 best-ranked as label candidates. `graph::place_labels` then keeps at most 28 of them, dropping any label whose box would overlap a higher-ranked one. The box of each label comes from `graph::label_box`: right of the node's drawn edge, centred on it, as wide as the estimated text plus `LABEL_PAD` on each side. The check runs on every frame, so it follows pan and zoom. Each kept label becomes a small element over the canvas with a translucent background, so its name stays readable over nodes and edges. The page paints through a canvas that records the real bounds and the paint time for the next frame. The chip shows node, edge and in-view counts and the paint time.

`graph_pointer` wires the mouse. A drag pans the camera and sets `drag_moved` once the pointer moved more than 2 units. On release, a click that did not drag asks `graph::pick` for the node under the cursor and calls `open_symbol`. The wheel zooms about the cursor.

`paint_graph` draws a frame. All edges go into one stroked path. Nodes become octagons batched into one filled path for each of the six palette colors, picked by community. When more nodes are in view than `DETAIL_LIMIT`, it draws density cells instead, with a lower edge budget (1200, not 2500) and a little transparency, and detail returns on zoom.

## Items

- `paint_graph` — paints the graph's edges and nodes in `[ox, oy, w, h]`: one stroked path carries every edge, and the shapes are batched into one filled path per color.

## Depends on

- [[Graph Module (codelore-app)]] — uses `Camera`, `DETAIL_LIMIT`, `GraphData`, `cell_size`

## Used by

- [[codelore-app]] — from `graph_view`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## Gotchas

- Batching is the whole point: one path with thousands of polygons costs far less than as many quads. Do not paint nodes one by one.
- Setting `CODELORE_GRAPH_STRESS` to a node count swaps in synthetic data and redraws every frame; clicks do not open symbols then.
- The frame time in the chip is a rate only in stress mode. Otherwise it is the idle time between paints, so the chip leaves it out.
- Node colors repeat after six communities, since the color index wraps.
- Labels are real elements over the canvas, not painted into it. Their overlap check uses an estimated text width (`label_width`), not a measured one, so a label can still touch another by a few pixels, or sit a little short or long of its text.
- The label's element height and padding come from `LABEL_HEIGHT` and `LABEL_PAD` in the geometry module, the same constants `label_box` uses. Change them in one place only.
- No test file reaches this code.

## See also

- [[_index]]
- [[codelore-app]]
