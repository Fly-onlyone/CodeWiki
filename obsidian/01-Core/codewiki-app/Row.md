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

- `pub fn new(icon: Glyph, label: impl Into<String>, action: Action) -> Self` — public method, returns `Self`; called by `file_row`, `home_page`, `note_rows`, `search_page` and 2 more.
- `pub fn code(mut self) -> Self` — public method, returns `Self`.
- `pub fn detail(mut self, detail: impl Into<String>) -> Self` — public method, returns `Self`.
- `pub fn selected(mut self, selected: bool) -> Self` — public method, returns `Self`.
- `pub fn highlighted(mut self, highlighted: bool) -> Self` — public method, returns `Self`.
- `pub fn aside(mut self, aside: Aside) -> Self` — A button at the row's end, after the ones added before.

## Depends on

- [[Doc Module]] — uses `Aside`
- [[Action]] — uses `Action`

## Used by

- [[codewiki-app]] — from `details`, `palette_view`, `review_queue`, `settings_frame`
- [[Live Module]] — from `file_page`, `file_row`, `home_page`, `note_rows`
- [[Doc View Module]] — from `choices_row`, `draw_row`
- [[Block]] — from `Block`

## Gotchas

- Order of `aside` calls is the order of the buttons at the row's end.
- Give every `Aside` a tooltip: the icon alone may not say what a click does.
- A press on an aside does not also press the row.
- `selected` and `highlighted` are separate. A row can be both, and the highlight does not mean the row is the open item.

## See also

- [[_index]]
- [[Doc Module]]
