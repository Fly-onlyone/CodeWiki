---
tags: [core, codewiki-app, module]
---

# Graph View Module

> Module `codewiki_app::app::graph_view` defining 1 items, including `paint_graph`.

## Source

- `crates/codewiki-app/src/app/graph_view.rs` — module `codewiki_app::app::graph_view`

## How it works

1. `AppView::graph_view` in [[codewiki-app]] calls `paint_graph`. `paint_graph` calls `visible_nodes`, then `visible_edges`, then `cell_size`, then `density_cells`, then `radius` (all in [[Graph Module (codewiki-app)]]).

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `paint_graph` — paints the graph's edges and nodes in `[ox, oy, w, h]`: one stroked path carries every edge, and the shapes are batched into one filled path per color.

## Depends on

- [[Graph Module (codewiki-app)]] — uses `DETAIL_LIMIT`, `GraphData`, `cell_size`, `density_cells`
- [[Camera]] — uses `Camera`

## Used by

- [[codewiki-app]] — from `graph_view`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
