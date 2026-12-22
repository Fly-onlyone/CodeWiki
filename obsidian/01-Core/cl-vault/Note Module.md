---
tags: [core, cl-vault, module]
---

# Note Module

> Parsing of a note's structure: frontmatter, title, summary, sections, links.

## What it does

Understands the shape of a wiki note. It reads a note's text into parts: frontmatter and tags, title, one-line summary, sections, links and word count. It also defines [[NoteKind]], which says which sections each kind of note has and which of them an agent writes. The kinds include code notes, suite notes about tests and workflow notes about CI. The linter, the explanation weaver and the health checks all rely on it.

## Source

- `crates/cl-vault/src/note.rs` — module `cl_vault::note`

## How it works

`Note::parse` walks the lines in four stages: before the title, expecting a summary, inside the summary, and the body. Frontmatter between `---` fences is read first and its tags go through `parse_tags`, which accepts `tags: [a, b]` or a block list. The `> ` lines under the title form the summary. Each `## ` heading starts a [[Section]]. Fenced code blocks are tracked, so their language is recorded and a heading inside them starts nothing. Links come from `extract_links`, and `count_words` counts prose only.

`split` and `join` are the exact way to cut a note into its head and sections and to put it together again. `join` is the one definition of a note's layout: a blank line, the heading, a blank line, the body. `weave` in [[Explanation Module]] uses both to replace the agent's sections and keep the rule-made ones.

The kind of a note fixes its template. `sections` lists the headings in order, `agent_sections` the ones an agent writes, and `fact_fences` says whether the code blocks of a section are rule-made facts. A suite note has its own agent sections, and a workflow note has three of its own: what it checks, when it fails and how to run it locally.

## Items

- `pub const TESTED_BY_SECTION: &str` — the section of a code note where rules list the tests that reach its code.
- `pub const TESTS_SECTION: &str` — the section of a code note where a coding agent says what its tests protect.
- `pub const WHAT_IT_DOES_SECTION: &str` — the section of a code note where a coding agent says what the thing is for.
- `pub const GOTCHAS_SECTION: &str` — the section of a note where a coding agent lists what can go wrong.
- [[NoteKind]] — what a note documents.
- [[Section]] — struct
- `pub struct WikiLink` — public struct; used by `Note`, `extract_links`.
- `pub struct Note` — public struct; used by `adopted_kind`, `cited_sources`, `lint_header`, `lint_length` and 4 more.
- `pub fn split(text: &str) -> (String, Vec<Section>)` — A note's head and its `## ` sections, in their order. The head is all that stands before the first section: frontmatter, title, summary and any prose under them. A `## ` line inside a fenced code block starts no section. `join` puts the two together again.
- `pub fn join(head: &str, sections: &[Section]) -> String` — A note from its head and its sections: the one definition of a note's layout. Each section is a blank line, its heading, a blank line and its body. A section with no body is left out.
- `fn push_line(current: &mut Option<Section>, preamble: &mut String, line: &str)` — private function; called by `Note::parse`.
- `fn parse_tags(front: &[String]) -> Vec<String>` — read `tags: [a, b]` or a YAML block list under `tags:`.
- `pub fn extract_links(text: &str) -> Vec<WikiLink>` — find `[[target]]`, `[[target|alias]]`, `[[target#heading]]` and `![[embed]]`. Text inside inline code spans is skipped.
- `fn count_words(prose: &str) -> usize` — private function, returns `usize`; called by `Note::parse`.

## Depends on

- [[Section]] — uses `Section`

## Used by

- [[cl-wiki]] — from `a_change_to_a_listed_test_file_puts_the_explanation_behind`, `a_code_note_lists_the_tests_that_reach_it`, `a_crate_with_no_tests_of_its_own_says_how_near_the_tests_of_others_are`, `a_listed_file_of_examples_that_leaves_the_list_no_longer_makes_the_note_behind`
- [[Lint Module]] — from `link_resolution_rate`, `lint`, `lint_header`, `lint_length`
- [[Decisions Module]] — from `build`, `list`, `status_of`, `why`
- [[Explanations Module]] — from `agent_sections`, `brief`, `lacks_tests_section`
- [[Adopt Module]] — from `adopt_existing`, `adopted_kind`, `cited_sources`
- [[Explanation Module]] — from `extract`, `weave`
- [[Card Module]] — from `card_text`, `line_text`
- [[Submit Module]] — from `sections`, `submit`

## Tested by

11 tests inline in `crates/cl-vault/src/note.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`, `crates/cl-wiki/tests/pipeline/testing_notes.rs`, `crates/cl-wiki/tests/pipeline/unmapped.rs`
- and 1 more

```sh
cargo test -p cl-vault --lib note::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline tests parse small notes. They hold in place that a note splits into its sections and joins again, that a `## ` line inside a fence starts no section, that `join` leaves out a section with no body, and that `split` reads a byte order mark and Windows line ends the same. They check that `parse` finds title, summary, sections, fenced code and tags (both list forms), that a multi-line summary and a missing title do not fail, that links are found outside code and not inside it, that embeds are marked, and that only prose counts as words.

They also pin the layout of each [[NoteKind]]: which sections an agent writes, that a concept or an integration opens with its purpose, that a concept lists its tests after its users and its tests section comes before `Gotchas`, and that suite and workflow notes have sections of their own, are explainable, and have no fact fences.

The tests of the `codelore` crate check that the Codex style skill quotes every kind's template, and that a new kind does not compile there until it is sorted in.

The pipeline tests check that every explainable note of two fixtures splits and joins to itself, that suite notes, the `Testing` note and tested code notes have the sections they should, and that the tests section is the agent's only for a note a test reaches. For languages with no parser, they check that the file-level project and folder notes are explainable and lint clean. The explanation and briefing tests reach the kinds through the brief and the queue.

Unprotected: an unclosed fence or frontmatter block, and a byte order mark given to `Note::parse` itself.

## Gotchas

- `join` leaves out a section with an empty body. A round trip through `split` and `join` keeps a note identical only if it has no empty sections.
- `extract_links` skips inline code spans, so a link in backticks is not a link. It accepts an alias and a heading part, and keeps only the target. A link with `!` before it is marked as an embed.
- Words in fenced code and frontmatter are not counted, so the length limits in [[Lint Module]] measure prose only.
- `Note::parse` and `split` both strip a byte order mark and read CRLF line endings the same as LF.
- `fact_fences` is true only for the `How it works` section of flow and operations notes. A diagram there is a rule-made fact, not agent text.
- `agent_sections` is empty for home, index, glossary and decision notes. No agent explains those.

## See also

- [[_index]]
- [[cl-vault]]
