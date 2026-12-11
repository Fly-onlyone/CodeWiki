---
tags: [core, codewiki-app, module]
---

# Table Module

> The tables of a generated page, and the rows of a list.

## Source

- `crates/codewiki-app/src/doc_view/table.rs` — module `codewiki_app::doc_view::table`

## How it works

1. `draw_strip` in [[Doc View Module]] calls `table_text`.
2. `draw_strip` in [[Doc View Module]] calls `table_head`. `table_head` calls `table_cell`. `table_cell` calls `holds_shares`.
3. `draw_strip` in [[Doc View Module]] calls `table_row`. `table_row` calls `table_cell`, then `draw_cell`. `draw_cell` calls `line` in [[Doc View Module]].
4. `draw` in [[Doc View Module]] calls `draw_table`. `draw_table` calls `table_text`, then `table_head`, then `table_row`.
5. `draw` in [[Doc View Module]] calls `draw_row`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn table_text(holder: Div) -> Div` — the text style of a table, on whatever holds its rows.
- `pub(super) fn table_cell(table: &Table, index: usize) -> Div` — A cell of column `index`, taking that column's share of the width.
- `pub(super) fn holds_shares(table: &Table, index: usize) -> bool` — whether column `index` of the table holds share cells.
- `pub(super) fn table_head(table: &Table, cx: &App) -> Div` — internal function, returns `Div`; called by `draw_strip`, `draw_table`.
- `table_row` — internal function, returns `AnyElement`; called by `draw_strip`, `draw_table`.
- `draw_table` — A whole table in one card: for a short table, or one inside a card.
- `pub(super) fn draw_cell(cell: &Cell, path: &str, page: &Page, cx: &App) -> AnyElement` — internal function, returns `AnyElement`; called by `table_row`.
- `pub(super) fn draw_row(row: &Row, id: ElementId, page: &Page) -> ListItemButton` — internal function, returns `ListItemButton`; called by `draw`.

## Depends on

- [[Doc View Module]] — uses `CELL_PADDING`, `HEAD_FILL`, `Page`, `ROW_HOVER`
- [[Row]] — uses `Row`, `code`, `selected`
- [[Doc Module]] — uses `Cell`, `Table`
- [[Controls Module]] — uses `row`
- [[Entrances Module]] — uses `STAGGER_CAP`
- [[Icons Module]] — uses `color`

## Used by

- [[Doc View Module]] — from `draw`, `draw_strip`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
