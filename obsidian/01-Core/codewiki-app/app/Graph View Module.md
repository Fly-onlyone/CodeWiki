---
tags: [core, codewiki-app, module]
---

# Graph View Module

> Module `codewiki_app::app::graph_view` defining 1 items, including `paint_graph`.

## What it does

This file draws the dependency graph page of the app: a canvas of nodes and edges that you can pan with a drag, zoom with the wheel, and click to open a symbol. Labels and a small status chip sit on top. It must stay fast on graphs of tens of thousands of nodes.

## Source

- `crates/codewiki-app/src/app/graph_view.rs` — module `codewiki_app::app::graph_view`

## How it works

`graph_view` builds the page. The first frame has no bounds yet, so it estimates the size from the window, then fits a camera to the data with `Camera::fit`. It picks the visible nodes and up to 28 label candidates, and paints through a canvas that records the real bounds and the paint time for the next frame. The chip shows node, edge and in-view counts and the paint time.

`graph_pointer` wires the mouse. A drag pans the camera and sets `drag_moved` once the pointer moved more than 2 units. On release, a click that did not drag asks `graph::pick` for the node under the cursor and calls `open_symbol`. The wheel zooms about the cursor.

`paint_graph` draws a frame. All edges go into one stroked path. Nodes become octagons batched into one filled path for each of the six palette colors, picked by community. When more nodes are in view than `DETAIL_LIMIT`, it draws density cells instead, with a lower edge budget (1200, not 2500) and a little transparency, and detail returns on zoom.

## Items

- `paint_graph` — paints the graph's edges and nodes in `[ox, oy, w, h]`: one stroked path carries every edge, and the shapes are batched into one filled path per color.

## Depends on

- [[Graph Module (codewiki-app)]] — uses `DETAIL_LIMIT`, `GraphData`, `cell_size`, `density_cells`
- [[Camera]] — uses `Camera`

## Used by

- [[codewiki-app]] — from `graph_view`

## Tested by

No test file reaches this code within three steps.

## Gotchas

- Batching is the whole point: one path with thousands of polygons costs far less than as many quads. Do not paint nodes one by one.
- Setting `CODEWIKI_GRAPH_STRESS` to a node count swaps in synthetic data and redraws every frame; clicks do not open symbols then.
- The frame time in the chip is a rate only in stress mode. Otherwise it is the idle time between paints.
- Node colors repeat after six communities, since the color index wraps.
- No test file reaches this code.

## See also

- [[_index]]
- [[codewiki-app]]
