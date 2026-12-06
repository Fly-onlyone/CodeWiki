---
tags: [core, codewiki-app, module]
---

# Doc Module

> What a generated page says, apart from how it is drawn.

## What it does

This module holds the data a generated page is made of. A page function turns backend data into a [[Doc]]: a title, a lead line and a list of [[Block]]s such as tables, cards, rows, settings controls and progress bars. The module has no drawing code. The doc view in [[Doc View Module]] draws a `Doc` with the `mui` components. Keeping the two apart lets a test read a page, its words and its actions, without a window.

## Source

- `crates/codewiki-app/src/doc.rs` — module `codewiki_app::doc`

## How it works

A page function builds a [[Doc]] from backend data with these pieces.

- Text is a [[Span]] (`text`, `strong`, `code`) or a link span (`file`, `symbol`, `note`) that carries an [[Action]]. A `Line` is a list of spans. `rich` turns backend text into a line: every second part between backticks becomes code.
- Tables are built from `Column::new` or `Column::numeric` and `Table::row`, with one `Cell` per column. A cell is a line, a chip with a tone, or a share bar.
- `Stat` is a headline number with an optional hint and a tone. `Row` is a pressable row with an icon, a detail and optional aside buttons (`Aside`). `Choice` and `Press` feed choice groups, selects and button rows.
- Settings controls are blocks too: `Switch`, `Select`, `Field`, `Secret`, `Setting`, `Choices` and `Buttons`. A control can carry a lock text that says why it cannot be changed, and a note that shows saving, saved or an error. A `Field` holds only an id: the typed text lives in the input the app keeps for that id. A `Select` has a `typeahead` flag: when set, typing on the closed control chooses, and each key runs the action of the choice it finds.
- `SecretState` says whether a secret setting is empty, being replaced, saved (with its last characters) or unreadable. Its `text` gives the line the page shows in place of the input.
- `Progress` shows how far long work is. A bar that is not `moving` stands still, as for work that waits.
- `Logo` draws the app's logo. `Search` marks the place of Home's search field. Its input belongs to the app, not to the `Doc`.

Test-only helpers on `Doc` read a page back: `flat`, `tables`, `headings`, `words`, `actions` and `fields`.

## Items

- [[Action]] — what following a link or pressing a row does.
- [[Span]] — A stretch of text within a line.
- `pub type Line = Vec<Span>` — A line of text made of spans.
- `pub fn text(text: impl Into<String>) -> Span` — public function, returns `Span`; called by `Cell::text`, `Doc::text`, `Doc::words`, `agents_card` and 29 more.
- `pub fn strong(text: impl Into<String>) -> Span` — public function, returns `Span`; called by `message_page`, `retire_page`, `review_empty_page`, `workspace_page`.
- `pub fn code(text: impl Into<String>) -> Span` — public function, returns `Span`; called by `agents_card`, `appearance`, `backend`, `contracts_page` and 15 more.
- `pub fn rich(source: &str) -> Line` — text from the backend, in which backticks mark code: `like this`.
- `pub fn file(path: &str) -> Span` — A link to a source file, labelled with its path.
- `pub fn symbol(qualified: &str) -> Span` — A link to a symbol, labelled with the last part of its name.
- `pub fn note(label: impl Into<String>, target: impl Into<String>) -> Span` — A link to a note, labelled `label`.
- `pub fn plain(line: &[Span]) -> String` — the text of a line with its styling dropped, for tests.
- `pub struct Stat` — one headline number.
- `pub struct Column` — A column of a table.
- `pub enum Cell` — what a table cell holds.
- `pub struct Table` — A table: columns, and rows of one cell for each.
- [[Row]] — A row that can be pressed.
- `pub struct Choice` — one choice among a few, shown as a group of toggle buttons.
- `pub struct Press` — one thing to press in a row of buttons.
- [[Block]] — A part of a page.
- [[Doc]] — A generated page.

And 3 more items.

## Depends on

- [[Settings Module]] — uses `Note`
- [[Action]] — uses `Action`
- [[Span]] — uses `Span`

## Used by

- [[Settings Pages Module]] — from `agents_card`, `appearance`, `backend`, `count_choices`
- [[Live Module]] — from `file_page`, `hit_target`, `home_page`, `hotspots_page`
- [[Doc View Module]] — from `SelectRequest`, `choice_tint`, `choices_row`, `draw`
- [[Pages Module]] — from `contracts_page`, `coupling_page`, `coverage_page`, `dead_code_page`
- [[codewiki-app]] — from `find_bar`, `review_actions`, `toolbar`
- [[Doc]] — from `tables`, `text`, `words`
- [[Settings View Module]] — from `OpenMenu`, `lists_themes`
- [[Row]] — from `Row`, `aside`

## Gotchas

- `Table::row` checks the cell count against the column count only with a debug assertion. A release build draws a ragged row without a warning.
- `rich` has no escape for a backtick. A text with an odd number of backticks turns its tail into code.
- `symbol` labels a link with the last part of the qualified name only, so two symbols with the same last part look alike. The link target keeps the full name.
- `Block::Search` holds no input. A page drawn without the app's input leaves the place empty, so a test cannot see the field.
- `plain`, `Cell::plain` and the `Doc` read-back helpers exist only in tests.
- `Doc::actions` skips locked switches, selects and secrets, and disabled buttons. A row's aside actions come right after the row's own. `Doc::fields` still lists a locked field.
- A page that adds a switch needs a matching `Action` variant that carries the state the click asks for, as `AgentsOpen` and `AgentsClose` do for the two switches that govern what coding agents may do with the project list.

## See also

- [[_index]]
- [[codewiki-app]]
