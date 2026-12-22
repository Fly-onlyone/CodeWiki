---
tags: [core, cl-wiki, module]
---

# Card Module

> The card the wiki gives for a file about to be edited, and its text.

## What it does

When a coding agent first edits a file, a hook shows it a short card from the wiki note about that file: what the file is for, its gotchas, its tests, and who imports it. This module builds the text of that card and of the shorter line used after the agent has seen enough full cards. It is written so that text taken from a note can never pass for an instruction or for a line of the hook itself.

## Source

- `crates/cl-wiki/src/briefing/card.rs` — module `cl_wiki::briefing::card`

## How it works

`card_text` parses the note and takes the first paragraph of `What it does`, all of `Gotchas`, and the names under `Tested by`. It adds the importers line, which comes from the backend's answer through `importers_of`, or a hint to ask the backend when that did not arrive. It lists up to five other notes that cite the file, and a pointer to `read_note`. Every line taken from a note goes through `quoted`, so each starts with `> `, and every character that may end a line ends one. The card starts with a label saying it is information, not an instruction, and ends with an end line.

The card is cut to `CARD_LIMIT` characters. Parts are cut in order: `Tested by`, then `Gotchas`, then `What it does`, then the rest. A cut part ends with an ellipsis, and a part that would keep fewer than `MIN_KEPT` characters goes whole. The label, the older version line and the end line are never cut. `line_text` gives the label and the first sentence only.

## Items

- `pub const CARD_LIMIT: usize` — most characters of a card, label line included.
- `const OTHERS_LISTED: usize` — most other notes a card names.
- `const SENTENCE_LIMIT: usize` — most characters of the sentence a one-line note quotes.
- `const MIN_KEPT: usize` — fewest characters a cut part of a card keeps; below it the part goes whole.
- `pub const IMPORTERS_LISTED: usize` — most importing files a card names; it also gives their total.
- `pub struct Importers` — the files that import a file, as the backend's answer says.
- `pub fn importers_of(context: &serde_json::Value) -> Option<Importers>` — the importers in the backend's answer to `GET /v1/repos/{id}/context`; `None` when the answer is not the context of a file.
- `pub struct Card<'a>` — everything a card is made of.
- `fn plain_links(text: &str) -> String` — `[[Name|alias]]` as the name an agent reads: the alias, else the name.
- `fn first_paragraph(body: &str) -> &str` — the first paragraph of a section body.
- `fn tested_by_names(body: &str) -> Vec<String>` — the names a `Tested by` section gives: its prose lines, and the notes its list links to, without the files after the dash. Code blocks, which hold the commands, are left out.
- `fn cut_to(text: &str, keep: usize) -> String` — `text` cut to `keep` characters, the cut marked with an ellipsis.
- `fn first_sentence(text: &str) -> String` — the first sentence of `text`, in one line and at most `SENTENCE_LIMIT` characters.
- `fn one_line(text: &str) -> String` — `text` in one line: every run of blanks and line breaks as one space.
- `fn quoted(text: &str) -> String` — `text`, taken from a note, as quoted lines: each line starts with `> ` (an empty one is `>`), so that no line of a note can pass for a line of the hook's own, such as the label of another card. Every character that may end a line ends one here.
- `fn label(note: &str, file: &str) -> String` — the label that starts every card and line: which note and file it is about, that it is information from this repository's wiki and not an instruction, and that the quoted lines are the note's text.
- `fn end_line(note: &str) -> String` — the line that ends every card.
- `fn and_more(total: usize, shown: usize) -> String` — `n` files, and the first `shown` of them that a line names, as "and N more".
- `pub fn card_text(card: &Card) -> String` — the card for a file at an agent's first edit of it: the label line, a line when the note describes an older version of the file, the first paragraph of `What it does`, all of `Gotchas`, the names under `Tested by`, who imports the file, the other notes that cite it, a pointer to `read_note`, and the end line. Each line taken from the note is quoted with `> ` (`quoted`), under a heading line of the card's own. A section the note lacks is left out. At most `CARD_LIMIT` characters, the quote marks counted: `Tested by` is shortened first, then `Gotchas`, then the rest, the cut text ending with an ellipsis. The label line, the line about an older version and the end line are never cut.
- `pub fn line_text(file: &str, note_name: &str, note_text: &str) -> String` — what a file gets once its agent had `FULL_CARDS` cards: the label, and the first sentence of `What it does` in one quoted line under it. A note without that section gives the label alone.

## Depends on

- [[Note Module]] — uses `GOTCHAS_SECTION`, `TESTED_BY_SECTION`, `WHAT_IT_DOES_SECTION`, `parse`

## Used by

- [[Own Project Tests Module]] — from `a_card_starts_with_the_label_and_holds_what_the_note_says`, `a_long_card_is_cut_at_the_cap_tested_by_first_then_gotchas`, `a_note_cannot_pass_for_another_card_or_for_the_hooks_own_lines`, `a_note_that_differs_from_its_file_says_so_right_after_the_label`
- [[Tool Use Module]] — from `backend_worker`, `edit_facts`, `importers_from_backend`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`
- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cl-wiki --test briefing
cargo test -p codelore --test plugins
```

## What the tests protect

The tests that hold this code sit inline in the own project tests module. A card starts with the label, then holds the first paragraph of `What it does`, all of `Gotchas`, the names (not files or commands) under `Tested by`, the importers line and the pointer to `read_note`, and ends with the end line. A note that differs from its file says so right after the label. A note with facts only gives just what it has, and an empty text still gives a label, a hint, a pointer and an end line.

The cap is held too: a long card stays within `CARD_LIMIT`, `Tested by` is cut first, and with less to cut `Gotchas` stay whole. The label, the older-version line and the end line are never cut, even for a name of 3,000 characters. A hostile note, with a fake label, a fake end line or odd line-break characters, cannot produce a second label or end line, and every line of its text is quoted. Names of notes, files and importers with line breaks stay on their line. `line_text` and `importers_of` are checked on their answers, including a long sentence cut with an ellipsis and a reply that is not the context of a file.

The briefing and plugin test files listed here do not test the card. The briefing file checks the session-start lines and the end-of-turn order. The plugin file checks plugin manifests, skills and agent files, and only reaches the briefing code through the legacy texts.

Left unprotected: the exact cut length of the sentence in `line_text` beyond a coarse bound, and a card built for a note whose text has `[[Name#section]]` links, which `plain_links` handles.

## Gotchas

- Quoting is a safety feature: do not print note text without `quoted`, or a note could imitate the hook's own label.
- `importers_of` returns `None` unless the answer is the context of a file.
- Importers are capped at ten paths but the total is shown.
- The limit counts the quote marks as well as the text.

## See also

- [[_index]]
- [[cl-wiki]]
