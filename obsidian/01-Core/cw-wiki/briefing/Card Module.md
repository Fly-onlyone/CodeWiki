---
tags: [core, cw-wiki, module]
---

# Card Module

> The card the wiki gives for a file about to be edited, and its text.

## Source

- `crates/cw-wiki/src/briefing/card.rs` — module `cw_wiki::briefing::card`

## How it works

1. `backend_worker` in [[Tool Use Module]] and `the_backends_answer_gives_the_importers_of_a_file` in [[Own Project Tests Module]] call `importers_of`.
2. `edit_facts` in [[Tool Use Module]] and `a_card_starts_with_the_label_and_holds_what_the_note_says` in [[Own Project Tests Module]], and 6 more, call `card_text`. `card_text` calls `Note::parse` in [[Note Module]], then `plain_links`, then `quoted`, then `first_paragraph`, then `tested_by_names`, then `one_line`, and 4 more. `tested_by_names` calls `plain_links`.
3. `edit_facts` in [[Tool Use Module]] and `a_note_cannot_pass_for_another_card_or_for_the_hooks_own_lines` in [[Own Project Tests Module]], and 1 more, call `line_text`. `line_text` calls `Note::parse` in [[Note Module]], then `first_sentence`, then `plain_links`, then `label`, then `quoted`. `first_sentence` calls `cut_to`. `label` calls `one_line`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`

```sh
cargo test -p cw-wiki --test briefing
```

## See also

- [[_index]]
- [[cw-wiki]]
