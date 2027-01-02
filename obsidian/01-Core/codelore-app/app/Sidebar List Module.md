---
tags: [core, codelore-app, module]
---

# Sidebar List Module

> The list of the sidebar: the tree of notes (`sidebar_tree`) as rows.

## What it does

Only the rows in view are drawn (`long_list`). A folder's row and the rows under it stand in one flat list, so that a folder of a thousand notes costs no more than one of ten; while a folder opens or closes, its rows are in a box that grows or shrinks.

## Source

- `crates/codelore-app/src/app/sidebar_list.rs` — module `codelore_app::app::sidebar_list`

## How it works

1. `AppView::sidebar_list` in [[codelore-app]] calls `heading`.
2. `AppView::content_rows` and `AppView::sidebar_list` in [[codelore-app]] call `elements`.
3. `AppView::folder_row` and `AppView::note_row` in [[codelore-app]] call `whole_name`. `whole_name` calls `text_width`.
4. `AppView::folder_row` in [[codelore-app]] calls `text_width`.

## Items

- `const HEADING_HEIGHT: f32` — `list.rs`, `SUBHEADER_HEIGHT`: the heading over a zone.
- `const ROW_SIDES: f32` — `list.rs`, `INSET`, `PADDING`, `INDENT`, `ICON`, `ICON_GAP` and `FONT`: the measures that say how much room a row leaves its label.
- `const COUNT_GAP: f32` — between the number of a folder's notes and its arrow.
- `const FOOT: f32` — under the last row.
- `const BACKSTAGE_GAP: f32` — over the folder behind the scenes, which has no heading.
- `fn heading(zone: &Zone) -> f32` — how high the heading over `zone` is.
- `struct Frame<'a>` — what the rows of one frame are drawn from.
- `fn elements(rows: LongList<AnyElement>) -> Div` — the rows as elements, each gap as an empty box.
- `pub(crate) struct FocusedRow` — the row of the list that the keyboard is on.
- `whole_name` — `row` with a tooltip that shows its `label` whole when the row cuts it off; `taken` is the room its indent and its far end take. While a `menu` is open there is none: it would lie over the menu of that row.
- `fn text_width(text: &str, size: f32, window: &mut Window, cx: &App) -> f32` — how wide the app's font sets `text` at `size`, in the weight of a selected row, the widest it can be.

And 4 more private items with no comment.

## Depends on

- [[Sidebar Tree Module]] — uses `BACKSTAGE`, `Content`, `Folder`, `Zone`
- [[codelore-app]] — uses `SIDEBAR_WIDTH`
- [[LongList]] — uses `LongList`

## Used by

- [[codelore-app]] — from `AppView`, `content_rows`, `folder_row`, `follow_focus`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## See also

- [[_index]]
- [[codelore-app]]
