---
tags: [core, codelore-app, module]
---

# Table Module

> The tables of a generated page, and the rows of a list.

## What it does

This file draws the tables of a generated page (health, coverage, hotspots and the like) and the clickable rows of a list. Its hard problem is column width. No head word, path, chip or progress bar may be cut or drawn over its neighbour. When a table cannot fit in its card without that, it keeps the parts that must not break and scrolls sideways, as a Material UI table container does.

## Source

- `crates/codelore-app/src/doc_view/table.rs` — module `codelore_app::doc_view::table`

## How it works

`draw_table` measures the columns and draws the head and rows as one card. `measured_floors` measures words in the table's fonts and caches the widths, because a hover redraws every frame.

`column_floors` sets each column's least width from two numbers of `column_needs`:

- Never break: the longest word of the head or text, the longest path part (a path breaks only after `/`), the longest word of a code span, a chip, a share bar with its label.
- Wished: also a whole code span and, for running text, a few words up to `TEXT_FLOOR_CHARS`. Numeric columns wish for nothing more.

Path and code are capped at `PATH_PART_CAP`. If the wished widths fit the room, they are used. Otherwise `give_way` brings every column toward its never-break width by the same share. A table that is still too wide keeps those widths and `scrolls_sideways`.

`sideways` draws a frame that takes only a sideways wheel turn, or Shift with the wheel. `sideways_bar` is always visible, so a cut column never looks like the whole table. `sideways_scroll` shares one handle across the strips.

`table_cell` shares the room by weight and never goes under the floor. `table_row` slides in the first rows and adds the hover bar and tint. `draw_cell` draws a line, a chip or a share bar. `draw_row` is a list button with icon buttons aside; a press there does not open the row. `row_keys` names rows by their action, with a count for repeats.

## Items

- `pub(super) fn table_text(holder: Div) -> Div` — the text style of a table, on whatever holds its rows.
- `pub(super) const PATH_PART_CAP: usize` — the most characters of a path a column makes room for on one line. A longer part of a path still breaks inside, rather than the table getting wider than the page.
- `pub(super) const TEXT_FLOOR_CHARS: usize` — the most characters of running text a column makes room for on one line. Without it a column of words had a floor of only its head's longest word, and a narrow window squeezed it to one word a line. A column whose text is all shorter asks only for its longest cell.
- `pub(super) fn table_cell(table: &Table, floors: &[f32], index: usize) -> Div` — A cell of column `index`, taking that column's share of the width and never less than its floor (see `column_floors`).
- `column_floors` — the narrowest each column of `table` gets, its padding included, in design units: room for the longest word of its head, for the longest part of a path or the whole of a code span in it (up to `PATH_PART_CAP` characters), for a few words of its text (up to `TEXT_FLOOR_CHARS`), and for a share's bar and label. A column narrower than its head's longest word had that word drawn over the column before it ("CoveredUncovered lines"); a path in a column narrower than its longest part broke inside a name ("src/ hook_brie fed.rs"), where a path is to break only after a `/`; and a share column narrower than its bar had the label drawn over the next column and the head wrapped ("Scor" / "e"). `head_word` measures a word in the head's font; `code_char` is the width of one character in the code font a path is set in. `room` is how wide the table can be, when known: floors that together ask for more give way, all by the same share, down to what never breaks (see `column_needs`). Those never give way: a table that needs more than its room keeps them and scrolls sideways (`scrolls_sideways`), as MUI's `TableContainer` does. Giving way further, down to the padding, broke the Tests page in a narrow window: the path broke inside its name ("tests" / "/" / "math." / "rs", "agent_proje" / "cts.rs"), the heads inside a word ("Ki" / "nd"), and the chip "integration" ran over the column after it.
- `pub(super) fn scrolls_sideways(floors: &[f32], room: Option<f32>) -> bool` — whether a table with these floors is wider than its `room`, and so is drawn in a frame that scrolls sideways (`sideways`).
- `pub(super) fn sideways_scroll(page: &Page, path: &str) -> ScrollHandle` — the handle that scrolls the table at `path` of `page` sideways.
- `pub(super) fn sideways_bar(scroll: &ScrollHandle) -> Div` — the scrollbar at the foot of what `scroll` moves sideways, over all of it. It is always there when something goes on past the edge: Windows hides a scrollbar until something scrolls, and a cut line or column then looked complete.
- `sideways` — `content`, `width` wide, in a frame as wide as its card that scrolls it sideways, with the scrollbar along its foot when `bar`. The wheel turned up or down still scrolls the page: the frame takes only a sideways turn (or Shift and the wheel), and does not turn the wheel into one.
- `fn give_way(low: &[f32], high: &[f32], room: f32) -> Vec<f32>` — `high` brought down toward `low` until together they fit in `room`, each column by the same share of what it asks above `low`, and never below it.
- `pub(super) const CHIP_ROOM: f32` — the room for a chip beside its label: the padding and the border of `feedback::chip` at its small size (`CHIP_SMALL` in gpui-mui).
- `column_needs` — what column `index` needs, its padding included, as two floors. The first is room for what never breaks: the longest word of its head and of its text, the longest part of a path, the longest word of a code span, a chip (it does not wrap), and a share's bar and label. The second, the floor when there is room for it, also keeps a code span such as a command whole (up to `PATH_PART_CAP` characters) and a few words of text on a line (up to `TEXT_FLOOR_CHARS`).
- `pub(super) fn measured_floors(table: &Table, room: Option<f32>, cx: &App) -> Vec<f32>` — `column_floors`, measured in the fonts the table is drawn in.
- `pub(super) fn holds_shares(table: &Table, index: usize) -> bool` — whether column `index` of the table holds share cells.
- `pub(super) fn table_head(table: &Table, floors: &[f32], cx: &App) -> Div` — internal function, returns `Div`; called by `draw_strip`, `draw_table`.
- `table_row` — internal function, returns `AnyElement`; called by `draw_strip`, `draw_table`.
- `draw_table` — A whole table in one card: for a short table, or one inside a card.
- `pub(super) fn draw_cell(cell: &Cell, path: &str, page: &Page, cx: &App) -> AnyElement` — internal function, returns `AnyElement`; called by `table_row`.
- `pub(super) fn row_keys(rows: &[Row]) -> Vec<String>` — what each row of a list is known by, in its element ids: what the row does, with a count for a second row that does the same. GPUI keeps an element's state, a tooltip shown included, under its id, and lets go of a tooltip only when the pointer moves. With rows known by their place, a row whose remove icon was clicked handed its place to the row below it, and that row took over the shown "Remove from list", which stayed where the removed icon had been. Known by what they do, rows keep their own state as rows above them come and go, and a removed row's goes with it.
- `pub(super) fn draw_row(row: &Row, id: ElementId, page: &Page) -> ListItemButton` — internal function, returns `ListItemButton`; called by `draw`.

And 6 more items.

## Depends on

- [[Doc View Module]] — uses `CELL_PADDING`, `HEAD_FILL`, `Page`, `ROW_HOVER`
- [[Doc Module]] — uses `Cell`, `Row`, `Table`, `code`
- [[Controls Module]] — uses `row`
- [[Entrances Module]] — uses `STAGGER_CAP`

## Used by

- [[Doc View Module]] — from `code_block`, `draw`, `draw_strip`

## Tested by

- `crates/codelore-app/src/doc_view/tests.rs`

```sh
cargo test -p codelore-app doc_view::tests::
```

## What the tests protect

The tests pin the column width rules, with made-up character widths in place of real fonts. A column keeps room for the longest word of its head, for a share bar with its label, and for a chip with its padding. A path breaks only after a `/`, and a very long part of a path cannot widen a table without end. A code span such as a command stays whole up to a cap. Running text gets a floor of a few words, and a column of numbers gets none for its text.

When room is short, the wished widths give way but never below what must not break. When even those do not fit, they are kept and the table scrolls sideways.

For list rows, `row_keys` gives a row the same key after a row above it is removed, and tells two rows with the same action apart.

Nothing draws here. `measured_floors` and its cache, the scroll handle shared by the strips, the wheel behaviour and the scrollbar, the row hover and slide in, the drawing of cells, and `draw_row` with its aside buttons could break unnoticed.

## Gotchas

- Rows are keyed by action, not by place. A key by place left a tooltip such as "Remove from list" behind on another row.
- Each floor has one pixel to spare.
- The head wraps as text, not as a flex item.
- The text floor is a character count times the width of a digit. A numeric column has none.
- No column gives way below its never-break floor, or a path, a head word or a chip would break.
- The scroll handles live in a thread-local map keyed by page serial and table path. It is emptied when it holds more than 256.

## See also

- [[_index]]
- [[codelore-app]]
