---
tags: [core, codelore-app]
---

# Block

> A part of a page.

## What it does

`Block` is one part of a generated page. A page function turns backend data into a `Doc`: a title, an optional lead, and a list of blocks. `Block` says what each part is, not how it looks. The [[Doc View Module]] draws it. Keeping the two apart lets a test read a page without a window.

There are blocks for text (heading, paragraph, list, code), data (stats, table, rows), grouping (card, which holds more blocks), and notices (alert, empty). There are also blocks for settings: switch, select, typed field, secret, choices, setting and buttons. `Progress` shows long work, `Logo` the app's logo, and `Search` marks the place of Home's search field.

## Source

- `crates/codelore-app/src/doc.rs` — definition of `Block`

## How it works

A page function builds a `Doc` and calls `push` for each block. A `Card` holds a list of blocks in `body`, so blocks nest through cards. Anything a user can press carries an [[Action]]. The view sends that action back to the app, which decides what to do.

Setting blocks carry no value of their own in two cases. A `Field` has an id, a [[FieldId]], and its text lives in the input the app keeps for that id. A `Secret` has an id and a `SecretState`, and never holds the secret. A setting can say why it cannot be changed, in `locked`. A `Select`, `Field` or `Secret` may also carry a settings `Note`.

A `Select` also has a `typeahead` flag. When it is set, typing on the closed control chooses a choice and runs its action, once per key. The view passes the flag to the select control of the published `gpui-mui` crate, which the app reaches as `crate::mui`. Settings pages turn it on only for settings that take effect at once on this machine (Theme, Zoom, App log level, Notes per session).

`Search` has the same shape: it holds nothing. The app owns the input, and the view draws it where the block marks. On Home, the text typed there filters the Recent projects rows of the same page in place; the block itself does not change.

In tests, `Doc::flat` opens cards out into one list of blocks. `words` and `actions` use it to read a page's text and its actions. `words` writes nothing for `Logo` and `Search`.

## Items

Declared as `pub enum Block`.

## Depends on

- [[Doc Module]] — uses `Choice`, `Line`, `Press`, `Row`
- [[Settings Module]] — uses `Note`
- [[Action]] — uses `Action`
- [[FieldId]] — uses `FieldId`

## Used by

- [[Settings Pages Module]] — from `agent_facts_card`, `agent_projects_card`, `agents_card`, `appearance`
- [[Embedder Module]] — from `in_use`, `model_rows`, `search`, `server_rows`
- [[Doc]] — from `Doc`, `flat`, `push`, `walk`
- [[Doc View Module]] — from `draw`, `draw_card`
- [[Backend Page Module]] — from `backend`, `job`
- [[Pages Module]] — from `file_list`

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

The tests in this file build small pages and read them back: headings, tables, words and actions, with a card opened out so its body counts and its chips show in the words. They also check that backticks in backend text mark code and that an unclosed backtick still shows its text.

The page tests hold which blocks a page is made of. Home has its logo, search field and rows in that order and no search without projects. Settings pages show each switch, select, field and secret with its state and, when locked, the reason. A running embedding job shows its progress and a cancel button, and a failed one says why. Proposal pages show a diff as a code block, a proposal that was held opens with a warning alert, and the sync page shows counts. The waiting page lists rows with why each note waits.

The drawing tests hold how a page is cut into strips: a long table becomes one strip for each row, a table inside a card stays whole, and a live update keeps the reader's place. They also hold the least width of each table column and when the table scrolls sideways.

Left open: no test draws a block on screen, so how a switch, a select, a progress bar or the logo looks is unchecked. The test helper `Doc::words` has a branch for each block, and adding a variant to the enum fails no test until a match on it is missing.

## Gotchas

- Adding a variant breaks every `match` on `Block`: the draw code in the view and the test helpers `words` and `actions`. Update them together.
- Cards nest. Code that walks a page must go into `Card` bodies, as `flat` does.
- A `Field` or `Secret` block does not hold its text. Read it from the input kept for its id.
- A `Switch` carries the state its click asks for in its action, so the page builds the opposite of `on`. The switches "Agents may open new projects" and "Agents may close projects" are plain `Switch` blocks in one card of Settings, Repositories; the wiki-facts switch has a card of its own.
- `Select::typeahead` must stay false for a setting that is sent to the backend (the backend's `select` helper sets it so). The backend answers later and in any order, so the control could end on a choice the backend does not have. It is also false for the proposal review mode, so that a key that happens to match never picks the dangerous Approve everything.
- `Progress` without a `share` only says that work goes on. A bar that is not `moving` stands still, for work that waits.
- `Search` shows nothing when a page is drawn without the app's input, for instance in a test.

## See also

- [[_index]]
- [[Doc Module]]
