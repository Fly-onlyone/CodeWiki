---
tags: [core, codewiki-app, module]
---

# Diagram Draw Module

> Module `codewiki_app::app::diagram_draw` defining 1 items, including `diagram_block`.

## Source

- `crates/codewiki-app/src/app/diagram_draw.rs` — module `codewiki_app::app::diagram_draw`

## How it works

1. `AppView::page_content` in [[codewiki-app]] calls `diagram_block`. `diagram_block` calls `units` in [[Diagram View Module]].

## Items

- `diagram_block` — A drawn diagram of a note, as wide as its labels need to read like the text around it and no wider than the column. GPUI shows a picture pixel for pixel, so the picture is shown at its size in diagram units (its pixels over the pixels per unit it has), times the zoom. A click opens it in the viewer.

## Depends on

- [[codewiki-app]] — uses `AppView`, `open_diagram`
- [[Diagram View Module]] — uses `units`
- [[Diagrams Module]] — uses `Picture`

## Used by

- [[codewiki-app]] — from `page_content`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
