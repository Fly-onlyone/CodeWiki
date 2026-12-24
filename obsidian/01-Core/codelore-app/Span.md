---
tags: [core, codelore-app]
---

# Span

> A stretch of text within a line.

## What it does

`Span` is a stretch of text inside one line of a generated page. A line is a `Vec<Span>`. A span is plain text, strong text, code, or a link. A link carries an [[Action]] that says what a click does, such as opening a note, a symbol or a file. It is a plain data type with no drawing code; the [[Doc View Module]] draws it.

## Source

- `crates/codelore-app/src/doc.rs` — definition of `Span`

## How it works

Small helpers in the [[Doc Module]] build spans: `text`, `strong`, `code`, and the link makers `file`, `symbol` and `note`. `file` labels a link with its path. `symbol` labels it with the last part of the qualified name. Both set `code: true`, so the label is set in the code font. `note` takes any label and sets `code: false`.

`rich` turns backend text into a line. It splits at backticks, so every second part, between two backticks, becomes a code span and the rest plain text. Empty parts are dropped. An unclosed backtick still shows its text.

A table cell can wrap a span or a whole line through `From<Span>` and `From<Line>`.

## Items

Declared as `pub enum Span`.

## Depends on

- [[Action]] — uses `Action`

## Used by

- [[Doc Module]] — from `Line`, `code`, `file`, `from`
- [[Doc View Module]] — from `draw_list`, `line`
- [[Embedder Module]] — from `serve_help`
- [[Doc]] — from `of_line`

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

The unit tests inside `crates/codelore-app/src/doc.rs` reach spans directly.

- A symbol link shows only the last part of the qualified name, keeps the full name in its `Action::Symbol`, and is set in the code font. A name with no `::` shows whole.
- `rich` turns backticks into code spans: code between two backticks, plain text around it, no empty spans, an empty string gives an empty line, and an unclosed backtick still shows its text.
- `Doc::actions` finds links inside a table cell and inside a card.

The page tests add promises about how pages use spans. In `crates/codelore-app/src/settings_pages/tests/backend.rs`, a server's start command is a `code` span, and no backtick is left in the page's words. In `crates/codelore-app/src/doc_view/tests.rs`, the column widths follow what a span holds: a path in a link breaks only after a slash, and a command in a code span keeps its whole text up to a cap.

The tests in `crates/codelore-app/src/settings_pages/tests/mod.rs`, `crates/codelore-app/src/live/tests/mod.rs` and `crates/codelore-app/src/live/tests/home.rs` read pages as plain words and actions. They would notice a lost word or a lost link, not a lost style.

Unprotected: `strong` alone, the `code` flag of a `file` link and the plain font of a `note` link, and the look of a span on screen.

## Gotchas

- `rich` has no escape for a backtick. An odd number of backticks leaves the last part as code.
- A link's `code` flag only changes the font. What a click does comes from its `Action`.
- Code that scans a page for actions must look into link spans too. The test helper `actions` does this with `of_line`, in text blocks, table cells and lists.

## See also

- [[_index]]
- [[Doc Module]]
