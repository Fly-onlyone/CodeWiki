---
tags: [core, codewiki-app, module]
---

# Table Module

> The tables of a generated page, and the rows of a list.

## Source

- `crates/codewiki-app/src/doc_view/table.rs` — module `codewiki_app::doc_view::table`

## How it works

1. `draw_strip` in [[Doc View Module]] calls `table_text`.
2. `draw_strip` in [[Doc View Module]] calls `measured_floors`. `measured_floors` calls `column_floors`. `column_floors` calls `holds_shares`, then `wanted_floors`.
3. `draw_strip` in [[Doc View Module]] calls `table_head`. `table_head` calls `table_cell`.
4. `draw_strip` in [[Doc View Module]] calls `table_row`. `table_row` calls `table_cell`, then `draw_cell`. `draw_cell` calls `line` in [[Doc View Module]].
5. `draw` in [[Doc View Module]] calls `draw_table`. `draw_table` calls `measured_floors`, then `table_text`, then `table_head`, then `table_row`.

2 more entry points: `row_keys`, `draw_row`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn table_text(holder: Div) -> Div` — the text style of a table, on whatever holds its rows.
- `pub(super) const PATH_PART_CAP: usize` — the most characters of a path a column makes room for on one line. A longer part of a path still breaks inside, rather than the table getting wider than the page.
- `pub(super) fn table_cell(table: &Table, floors: &[f32], index: usize) -> Div` — A cell of column `index`, taking that column's share of the width and never less than its floor (see `column_floors`).
- `column_floors` — the narrowest each column of `table` gets, its padding included, in design units: room for the longest word of its head, for the longest part of a path in it, and for a share's bar and label. A column narrower than its head's longest word had that word drawn over the column before it ("CoveredUncovered lines"); a path in a column narrower than its longest part broke inside a name ("src/ hook_brie fed.rs"), where a path is to break only after a `/`; and a share column narrower than its bar had the label drawn over the next column and the head wrapped ("Scor" / "e"). `head_word` measures a word in the head's font; `code_char` is the width of one character in the code font a path is set in. `room` is how wide the table can be, when known: floors that together ask for more give way, all by the same share, down to a share column's bar and label and every other column's padding. The table then stays inside its card, and a head that has to break inside a word breaks inside its own column.
- `fn wanted_floors(table: &Table, head_word: impl Fn(&str) -> f32, code_char: f32) -> Vec<f32>` — the floors of `column_floors` when there is room for them all.
- `fn longest_path_part(cell: &Cell) -> usize` — the most characters a path in `cell` holds between two places it may break, which is after a `/`: a path is a link in the code font.
- `pub(super) fn measured_floors(table: &Table, room: Option<f32>, cx: &App) -> Vec<f32>` — `column_floors`, measured in the fonts the table is drawn in.
- `pub(super) fn holds_shares(table: &Table, index: usize) -> bool` — whether column `index` of the table holds share cells.
- `pub(super) fn table_head(table: &Table, floors: &[f32], cx: &App) -> Div` — internal function, returns `Div`; called by `draw_strip`, `draw_table`.
- `table_row` — internal function, returns `AnyElement`; called by `draw_strip`, `draw_table`.
- `draw_table` — A whole table in one card: for a short table, or one inside a card.
- `pub(super) fn draw_cell(cell: &Cell, path: &str, page: &Page, cx: &App) -> AnyElement` — internal function, returns `AnyElement`; called by `table_row`.
- `pub(super) fn row_keys(rows: &[Row]) -> Vec<String>` — what each row of a list is known by, in its element ids: what the row does, with a count for a second row that does the same. GPUI keeps an element's state, a tooltip shown included, under its id, and lets go of a tooltip only when the pointer moves. With rows known by their place, a row whose remove icon was clicked handed its place to the row below it, and that row took over the shown "Remove from list", which stayed where the removed icon had been. Known by what they do, rows keep their own state as rows above them come and go, and a removed row's goes with it.
- `pub(super) fn draw_row(row: &Row, id: ElementId, page: &Page) -> ListItemButton` — internal function, returns `ListItemButton`; called by `draw`.

## Depends on

- [[Doc View Module]] — uses `CELL_PADDING`, `HEAD_FILL`, `Page`, `ROW_HOVER`
- [[Row]] — uses `Row`, `code`, `selected`
- [[Doc Module]] — uses `Cell`, `Table`
- [[Constellation Module]] — uses `advance`
- [[Controls Module]] — uses `row`
- [[Entrances Module]] — uses `STAGGER_CAP`
- [[Icons Module]] — uses `color`

## Used by

- [[Doc View Module]] — from `a_very_long_part_of_a_path_does_not_widen_the_table_without_end`, `draw`, `draw_strip`, `floors_of`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
