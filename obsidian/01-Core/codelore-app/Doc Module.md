---
tags: [core, codelore-app, module]
---

# Doc Module

> What a generated page says, apart from how it is drawn.

## What it does

This module holds the data a generated page is made of. A page function turns backend data into a [[Doc]]: a title, a lead line and a list of [[Block]]s such as tables, cards, pressable `Row`s, settings controls and progress bars. The module has no drawing code. The doc view in [[Doc View Module]] draws a `Doc` with the `mui` components. Keeping the two apart lets a test read a page, its words and its actions, without a window.

## Source

- `crates/codelore-app/src/doc.rs` — module `codelore_app::doc`

## How it works

A page function builds a [[Doc]] from backend data with these pieces.

- Text is a [[Span]] (`text`, `strong`, `code`) or a link span (`file`, `symbol`, `note`) that carries an [[Action]]. A `Line` is a list of spans. `rich` turns backend text into a line: every second part between backticks becomes code.
- Tables are built from `Column::new` or `Column::numeric` and `Table::row`, with one `Cell` per column: a line, a chip with a tone, or a share bar.
- `Stat` is a headline number with a hint and a tone. Row is a pressable row with an icon, a detail and optional `Aside` buttons. It has two marks: `selected` (the current item) and `highlighted` (the row a key would open). `Choice` and `Press` feed choice groups, selects and button rows.
- Settings controls are blocks: `Switch`, `Select`, `Field`, `Secret`, `Setting`, `Choices` and `Buttons`. A control can carry a lock text and a note that shows saving, saved or an error. A `Field` holds only an id: the typed text lives in the app's input. A `Select` with `typeahead` set chooses as keys are typed, and each key runs the action of the choice it finds.
- `SecretState` says whether a secret is empty, being replaced, saved (with its last characters) or unreadable.
- `Progress` shows how far long work is; a bar that is not `moving` stands still.
- `Logo` draws the app's logo. `Search` marks the place of Home's search field. Its input belongs to the app: it builds Home's page again from the field's text, so the Recent projects list shows only matches, one row highlighted.

Test-only helpers on `Doc` read a page back: `flat`, `tables`, `headings`, `words`, `actions` and `fields`.

## Items

- [[Action]] — what following a link or pressing a row does.
- [[Span]] — A stretch of text within a line.
- `pub type Line = Vec<Span>` — A line of text made of spans.
- `pub fn text(text: impl Into<String>) -> Span` — public function, returns `Span`; called by `Cell::text`, `Doc::text`, `Doc::words`, `agents_card` and 30 more.
- `pub fn strong(text: impl Into<String>) -> Span` — public function, returns `Span`; called by `message_page`, `retire_page`, `review_empty_page`, `workspace_page`.
- `pub fn code(text: impl Into<String>) -> Span` — public function, returns `Span`; called by `agents_card`, `appearance`, `backend`, `contracts_page` and 16 more.
- `pub fn rich(source: &str) -> Line` — text from the backend, in which backticks mark code: `like this`.
- `pub fn file(path: &str) -> Span` — A link to a source file, labelled with its path.
- `pub fn symbol(qualified: &str) -> Span` — A link to a symbol, labelled with the last part of its name.
- `pub fn note(label: impl Into<String>, target: impl Into<String>) -> Span` — A link to a note, labelled `label`.
- `pub fn plain(line: &[Span]) -> String` — the text of a line with its styling dropped, for tests.
- `pub struct Stat` — one headline number.
- `pub struct Column` — A column of a table.
- `pub enum Cell` — what a table cell holds.
- `pub struct Table` — A table: columns, and rows of one cell for each.
- `pub struct Row` — A row that can be pressed.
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

- [[Live Module]] — from `a_held_proposal_opens_with_who_held_it_and_why`, `a_proposal_shows_its_patch_as_a_diff`, `asides_of`, `file_page`
- [[Settings Pages Module]] — from `agents_card`, `alert_texts`, `appearance`, `choosing_approve_everything_arms_it_and_only_the_confirmation_saves_it`
- [[Table Module]] — from `code_span_chars`, `code_word_chars`, `column_floors`, `column_needs`
- [[Doc View Module]] — from `SelectRequest`, `a_chip_column_keeps_its_chip_whole_and_the_table_scrolls_when_it_cannot_fit`, `a_column_keeps_room_for_the_longest_word_of_its_head`, `a_command_in_a_code_span_keeps_its_whole_text_up_to_the_cap`
- [[Pages Module]] — from `contracts_page`, `coupling_page`, `coverage_page`, `dead_code_page`
- [[Embedder Module]] — from `in_use`, `model_rows`, `search`, `serve_help`
- [[codelore-app]] — from `review_actions`, `settings_categories`, `settings_menu_view`
- [[Controls Module]] — from `choice_tint`, `secret_control`, `select_control`

## Tested by

5 tests inline in `crates/codelore-app/src/doc.rs`.

- `crates/codelore-app/src/doc_view/tests.rs`
- `crates/codelore-app/src/live/tests/home.rs`
- `crates/codelore-app/src/live/tests/mod.rs`
- `crates/codelore-app/src/settings_pages/tests/backend.rs`
- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app doc::
cargo test -p codelore-app doc_view::tests::
cargo test -p codelore-app live::tests::home::
cargo test -p codelore-app live::tests::
cargo test -p codelore-app settings_pages::tests::backend::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The tests are unit tests inside `crates/codelore-app/src/doc.rs`. They build small pages by hand and read them back with the test-only helpers.

They hold these promises:

- `symbol` labels a link with the last part of a qualified name, keeps the full name in its action, and sets it in the code font.
- `rich` turns the text between backticks into code, keeps plain text plain, returns nothing for an empty string, and still shows the text after an unclosed backtick.
- `plain` drops the styling of a line.
- A page gives up its headings, tables, words and actions in order, including the headings of a card and a link inside a card.
- A row's aside actions come right after the row's own action.

What they leave unprotected: most of the block kinds. No test builds a `Switch`, `Select`, `Field`, `Secret`, `Buttons` or `Progress` block, so the lock rules of `actions`, the secret states, `fields`, and the saving notes of `words` are not checked here. The debug assertion in `Table::row`, `SecretState::text`, and the builder methods of `Stat`, `Column` and `Row` are not tried either. Pages elsewhere (see [[Pages Module]] and [[Settings Pages Module]]) use these helpers in their own tests, and that is where those rules are exercised.

## Gotchas

- `Table::row` checks the cell count against the column count only with a debug assertion. A release build draws a ragged row without a warning.
- `rich` has no escape for a backtick. A text with an odd number of backticks turns its tail into code.
- `symbol` labels a link with the last part of the qualified name only, so two symbols with the same last part look alike. The link target keeps the full name.
- `Block::Search` holds no input. A page drawn without the app's input leaves the place empty.
- `Row::highlighted` is not `selected`. Home sets it only while its list is filtered.
- `plain`, `Cell::plain` and the `Doc` read-back helpers exist only in tests.
- `Doc::actions` skips locked switches, selects and secrets, and disabled buttons. A row's aside actions come right after the row's own. `Doc::fields` still lists a locked field, and a secret only while its input shows (empty or being replaced).
- A page that adds a switch needs a matching `Action` variant that carries the state the click asks for, as `AgentsOpen` and `AgentsClose` do. A mode that needs a second click, such as Approve everything, uses a separate confirming variant.

## See also

- [[_index]]
- [[codelore-app]]
