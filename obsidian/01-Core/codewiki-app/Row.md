---
tags: [core, codewiki-app]
---

# Row

> A row that can be pressed.

## What it does

A `Row` is one line of a list in the app's own pages: an icon, a label, an action to run when it is pressed, and optional extras. Pages such as the home page, file lists, search results and the command palette describe their lines as rows, and the [[Doc View Module]] draws them. A row holds data only; it does not draw itself.

## Source

- `crates/codewiki-app/src/doc.rs` — definition of `Row`

## How it works

`Row::new` takes the icon, the label and the [[Action]] that a press runs. Builder methods then adjust it: `code` sets the label in the code font, `detail` adds a second, quieter text after the label, `selected` draws it as the current item of the list, `highlighted` draws it as the row a key would open, and `aside` adds a small round icon button at the row's end, after the ones added before. An `Aside` has its own icon, tooltip, `on` state (drawn switched on) and action. A click on an aside runs the aside's action, not the row's.

Home's Recent projects list uses both marks: the open project is `selected`, and while the list is filtered the row Enter would open is `highlighted`.

## Items

Declared as `pub struct Row`.

Members:

- `pub fn new(icon: Glyph, label: impl Into<String>, action: Action) -> Self` — public method, returns `Self`; called by `file_row`, `home_page`, `note_rows`, `project_row` and 3 more.
- `pub fn code(mut self) -> Self` — public method, returns `Self`.
- `pub fn detail(mut self, detail: impl Into<String>) -> Self` — public method, returns `Self`.
- `pub fn selected(mut self, selected: bool) -> Self` — public method, returns `Self`.
- `pub fn highlighted(mut self, highlighted: bool) -> Self` — public method, returns `Self`.
- `pub fn aside(mut self, aside: Aside) -> Self` — A button at the row's end, after the ones added before.

## Depends on

- [[Doc Module]] — uses `Aside`
- [[Action]] — uses `Action`

## Used by

- [[Live Module]] — from `file_page`, `file_row`, `note_rows`, `related`
- [[codewiki-app]] — from `details`, `palette_view`, `settings_categories`, `settings_menu_view`
- [[Doc View Module]] — from `choices_row`, `rows_are_known_by_what_they_do_not_by_their_place`
- [[Table Module]] — from `draw_row`, `row_keys`
- [[Home Module]] — from `home_page`, `project_row`
- [[Menus Module]] — from `theme_menu_item`
- [[Block]] — from `Block`

## Tested by

5 tests inline in `crates/codewiki-app/src/doc.rs`.

```sh
cargo test -p codewiki-app doc::
```

## What the tests protect

A test reaches `Row` closely. It builds a page with two rows, the first with two asides, and checks the actions the page lists: the row's own action first, then its asides in the order they were added, then the next row. So the order of `aside` calls is held in place, and an aside's action is listed as its own, apart from the row's. Another test builds a page with a table, a card and a note link, and reads its headings, words and actions; it holds the helpers that other pages' tests use to read a page without a window, and does not use `Row`.

Not protected: the builders `code`, `detail`, `selected` and `highlighted`, which no test sets or reads. That a click on an aside does not also press the row is a rule of the drawing code in the doc view, and nothing here checks it. The state `on` of an aside and the tooltip are not checked either. Tests of the pages that build rows (home, search, files) may cover a row's use, but none of them targets the row itself.

## Gotchas

- The order of `aside` calls is the order of the buttons at the row's end.
- Give every `Aside` a tooltip: the icon alone may not say what a click does.
- A press on an aside does not also press the row.
- `selected` and `highlighted` are separate. A row can be both, and the highlight does not mean the row is the open item.

## See also

- [[_index]]
- [[Doc Module]]
