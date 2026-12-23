---
tags: [core, cl-wiki, module]
---

# Words Module

> The small words a note is written with: names in title case, counts with their noun, lists joined with "and".

## What it does

The small text helpers that the generated notes use to write sentences: a name in title case, a number with its noun, a list joined with "and", and a set of helpers that make a folder or file name safe to put into a note. A repository can hold names with backticks, line breaks, invisible characters or `%%` in them, and such a name could end a code span early, start a comment or read as a link. The planner, the renderer and the file-level map all need these helpers, so they live in a module of their own.

## Source

- `crates/cl-wiki/src/words.rs` — module `cl_wiki::words`

## How it works

`title_case` splits a name at `_` and `-`, drops empty pieces, raises the first letter of each piece and joins the pieces with spaces. `count` writes `1 module` for 1 and the noun with an `s` added for any other number, zero included. `join_and` writes nothing for an empty list, the one item alone, `a and b` for two, and `a, b, and c` for three or more.

The safety helpers work like this:

- `one_line` turns control and invisible characters into spaces and joins the words with single spaces.
- `span` puts any text in a code span: a backtick becomes an apostrophe, line breaks go through `one_line`, an empty text is `(empty)`, and a text that would read as a file with a line number gets a space at its end.
- `title_safe` leaves a name as it is unless it holds a backtick, a control or hidden character, `%` in a name with `%%`, or `$` in a name with two or more. Then those characters are replaced and runs of spaces become one. The joiners U+200C and U+200D and the variation selectors are kept, because ordinary names use them: Persian and Indic words, emoji.
- `path_span` writes a path in backticks as it is, and sends only a path with a backtick, a control or hidden character, or a line-number look through `span`.

## Items

- `pub(crate) fn title_case(snake: &str) -> String` — `hash` -> `Hash`, `note_lifecycle` -> `Note Lifecycle`.
- `pub(crate) fn one_line(text: &str) -> String` — `text` as one line, its line ends, tabs and runs of spaces made single spaces.
- `pub(crate) fn span(text: &str) -> String` — `text` in a code span, whatever it holds: a backtick becomes an apostrophe, a line break a space, an empty text `(empty)`, and a text that would read as a file with a line number gets a space at its end.
- `fn is_hidden_mark(c: char) -> bool` — whether `c` is an invisible character that a name has no use for. The joiners (U+200C, U+200D) and the variation selectors belong to ordinary names: Persian and Indic words, emoji.
- `pub(crate) fn title_safe(name: &str) -> String` — A folder or file name as a title holds it. A name that cannot start a comment, a formula or a code span is left as it is. Else a backtick is an apostrophe, a control or hidden character is a space, every `%` of a name with `%%` is a space, every `$` of a name with two or more is a space, and runs of spaces are one.
- `pub(crate) fn path_span(path: &str) -> String` — A path in a code span. A path stands as it is; one with a backtick, a control or invisible character, or one that reads as a file with a line number, goes through `span`, so that the rest of its name cannot read as a tag or a link.
- `pub(crate) fn join_and(items: &[String]) -> String` — `a`, `a and b`, `a, b, and c`.
- `pub(crate) fn count(n: usize, noun: &str) -> String` — `1 module`, `3 modules`.

## Depends on

- [[Lint Module]] — uses `is_line_ref`
- [[Workflows Module]] — uses `is_invisible`

## Used by

- [[cl-wiki]] — from `hand_zone_section`, `job_lines`, `listed_files`, `render_crate`
- [[Filemap Module]] — from `file_lines`, `folder_bullet`, `folder_sections`, `folder_summary`
- [[Ci Module (render)]] — from `cut`, `list_and`, `node_label`, `quoted`
- [[Stages Module]] — from `file_notes`, `startup_flow_notes`, `unit_notes`
- [[Plan Module]] — from `module_title`
- [[Render Module]] — from `formats_lists_and_labels`
- [[Test Notes Module]] — from `own_tests`
- [[Suites Module]] — from `suites`

## Tested by

4 tests inline in `crates/cl-wiki/src/words.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --lib words::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline tests pin the helpers on examples. `title_case` gives `Hash`, `Note Lifecycle` and `Cw Core`, so both separators are treated alike. `title_safe` keeps ordinary names whole (spaces inside, `%`, a lone `$`, Japanese, emoji, the Persian and family-emoji joiners) and changes a name only for a backtick, a line break or direction mark, `%%`, or two dollar signs. `path_span` leaves ordinary paths alone, including the `.github/workflows` path and a path with a colon, and changes the ones that could break a note. `count` and `join_and` have one example each for one, two and three items.

The pipeline suites run the generator end to end and use the helpers only through the notes that come out. Their `run_settled` helper lints every generated note in strict mode, checks that every link resolves and that a second run writes nothing, so a helper that produced a broken title or span would fail there. The explained-note, test-suite and move tests assert on exact note text and names, such as module titles, `Pricing Module (store)` style titles of notes that move between packages, and the counts and lists in suite notes. They do not feed in names with backticks or hidden marks. The agent-docs suite checks the routing table written into the briefing and does not call these helpers on odd names.

The health and decisions suites only generate a small wiki as a setup step. Their asserts are about dead code, documentation drift, file scores and decision records, not about how a name is written.

Left unprotected: `count(0, ...)`, an empty list and a one-item list in `join_and`, a name with empty pieces such as a double underscore, `one_line` and `span` on their own, and nouns with an irregular plural.

## Gotchas

- `count` only adds `s`. It cannot make an irregular plural, so a noun must be one that takes a plain `s` (`other language` gives `other languages`).
- `title_case` keeps the rest of each word as written and treats `-` like `_`, so `cl-core` gives `Cw Core`.
- `title_safe` changes `%` and `$` only when the name holds `%%` or at least two `$`. A name with one of each stays as it is.
- Invisible characters that make up ordinary names stay; `is_hidden_mark` removes only the others, such as direction marks.
- All the helpers are `pub(crate)`. Code outside the crate cannot call them.

## See also

- [[_index]]
- [[cl-wiki]]
