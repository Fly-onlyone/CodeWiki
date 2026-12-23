---
tags: [core, codelore-app]
---

# Doc

> A generated page.

## What it does

`Doc` is one generated page of the app: a title, an optional lead line under it, and a list of [[Block]]s. A page function in the live or settings code turns backend data into a `Doc`. The doc view then draws it. `Doc` holds no drawing code, so a test can build a page and read it without a window.

## Source

- `crates/codelore-app/src/doc.rs` — definition of `Doc`

## How it works

A page starts with `Doc::new(title)`, optionally `lead`, and then fills itself with `push`, or with the shortcuts `heading` and `text`. The blocks stay in order. A [[Block]] such as a card holds its own list of blocks, so a page is a tree.

Six methods exist only in tests and read a page back:

- `flat` lists every block, with card bodies opened out.
- `tables`, `headings` and `words` pick out tables, headings and all visible text, one block to a line. `words` also adds a control's help line, the detail of a select, and for a locked or saving control, its lock text and saving note.
- `actions` lists every [[Action]] a link, row (and its aside buttons), button, choice, unlocked switch or select, or secret control carries. Disabled buttons are left out.
- `fields` lists the inputs the page asks the user to fill in.

Page tests use these to check what a page says and offers. The [[Doc View Module]] draws the same tree in the app.

## Items

Declared as `pub struct Doc`.

Members:

- `pub fn new(title: impl Into<String>) -> Self` — public method, returns `Self`; called by `contracts_page`, `coupling_page`, `coverage_page`, `dead_code_page` and 21 more.
- `pub fn lead(mut self, lead: impl Into<String>) -> Self` — public method, returns `Self`.
- `pub fn push(&mut self, block: Block)` — public method; called by `Doc::actions`, `Doc::heading`, `Doc::text`, `Doc::words` and 2 more.
- `pub fn heading(&mut self, title: impl Into<String>)` — public method.
- `pub fn text(&mut self, line: impl Into<String>)` — public method; called by `Doc::words`.
- `pub fn flat(&self) -> Vec<&Block>` — every block, with the bodies of cards opened out.
- `pub fn tables(&self) -> Vec<&Table>` — the tables of the page, in order.
- `pub fn headings(&self) -> Vec<&str>` — section headings and card titles, in order.
- `pub fn words(&self) -> String` — all the words of the page, one block to a line.
- `pub fn actions(&self) -> Vec<Action>` — every action a link, row or button of the page carries.
- `pub fn fields(&self) -> Vec<FieldId>` — the fields the page asks the user to type into, in order. A locked one is listed too: its input shows the value, and takes none.

## Depends on

- [[Doc Module]] — uses `Table`, `note`, `plain`, `text`
- [[Action]] — uses `Action`
- [[Block]] — uses `Block`
- [[Span]] — uses `Span`
- [[FieldId]] — uses `FieldId`

## Used by

- [[Live Module]] — from `a_held_proposal_opens_with_who_held_it_and_why`, `a_message_page_says_one_thing`, `a_note_hit_opens_the_note_by_its_vault_path`, `a_project_says_how_many_worktrees_it_has_and_an_open_worktree_whose_it_is`
- [[Settings Pages Module]] — from `a_backend_on_another_machine_shows_its_settings_and_takes_none`, `a_backend_that_cannot_save_a_key_says_where_to_put_it`, `a_failed_job_says_why`, `a_job_that_is_over_leaves_its_word`
- [[Pages Module]] — from `contracts_page`, `coupling_page`, `coverage_page`, `dead_code_page`
- [[Doc View Module]] — from `DocPage`, `a_short_table_is_one_strip_and_a_long_one_is_a_strip_a_row`, `a_table_inside_a_card_stays_whole`, `an_empty_page_is_only_its_title`
- [[codelore-app]] — from `Page`, `doc_element`, `home_doc`, `open_global`
- [[Home Module]] — from `home_page`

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

The tests are unit tests inside `crates/codelore-app/src/doc.rs`. One of them builds a `Doc` by hand, with a heading, a table and a card, and reads it back.

It holds these promises of `Doc`:

- `headings` lists section headings and card titles in order, and opens out the body of a card.
- `tables` and the table's plain text give the rows as the reader sees them.
- `words` starts with the title and the lead, then one line per block, and writes a card with its chips.
- `actions` returns the links of the page in order, including a link inside a card. Another test shows that a row's aside actions follow the row's own action.

What they leave unprotected: the rules for controls. No test checks that `actions` skips a locked switch, select or secret and a disabled button, that `fields` lists a locked field, or that a saved secret lists replace and remove. `Doc::new` with `lead`, `push` and `text` are only used to set up the page, so they are not tested on their own. Page tests in other modules read their pages with these helpers, so a mistake here would show up there, with a less direct message.

## Gotchas

- `flat`, `tables`, `headings`, `words`, `actions` and `fields` exist only under test. They are not in the shipped app.
- A locked switch, select or secret offers no action in `actions`, because nothing can be done there. A disabled button is skipped too. A locked field is still listed in `fields`, since its input shows the value.
- A secret lists an input in `fields` only while empty or being replaced. A saved one lists replace and remove actions instead.
- `Doc` is `Default`, with an empty title, so a blank page is easy to create by accident.
- Home's `Doc` is built again on every frame, and again when its search text changes. Keep a page function cheap and free of state: the filter text and the highlight come in as arguments, not from an earlier `Doc`.

## See also

- [[_index]]
- [[Doc Module]]
