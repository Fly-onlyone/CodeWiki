---
tags: [core, cw-vault, module]
---

# Lint Module

> Style linter for vault notes.

## What it does

The style checker for vault notes. It reads a note's text and returns a list of issues, each with a rule name, a severity and a message. Notes that CodeLore writes are checked in strict mode and must have no errors before they are saved. Notes a person wrote or edited are checked in tolerant mode, where structure rules only warn.

## Source

- `crates/cw-vault/src/lint.rs` — module `cw_vault::lint`

## How it works

`lint` parses the text with `Note::parse` from [[Note Module]]. The severity of structure rules, called structural, is `Error` in strict mode and `Warning` in tolerant mode. It checks in this order:

1. Frontmatter holds only `tags`, and the tags are not empty.
2. A `# Title` and a one-line `>` summary exist. The home note may have its summary after an introduction.
3. Sections follow the template of the note's [[NoteKind]]: known names, right order, none empty. Tolerant mode accepts a few extra section names that hand-written vaults use.
4. A `See also` section exists and its first link is `_index` (or `_HOME` for top-level maps).
5. Length: too few words, or more than the kind's maximum (`max_words`), is a warning. Concept, suite and workflow notes get the largest limit, integration notes a middle one, every other kind the smallest.
6. Every link must resolve in the [[Registry]]; embeds are banned.
7. In strict mode a Mermaid diagram outside a flow, workflow or operations note is a warning.
8. `lint_lines` scans line by line, skipping frontmatter and fenced code. It bans callouts, checklists, inline `#tags`, Markdown links and code spans that read as a file with a line number.

`link_resolution_rate` reports the share of links across many notes that resolve.

## Items

- `pub enum Severity` — public enum; used by `Issue`, `lint`, `lint_header`, `lint_length` and 4 more.
- `pub struct Issue` — public struct; used by `lint`.
- `pub enum Mode` — public enum; used by `lint`, `lint_sections`.
- `pub const MIN_WORDS: usize` — public constant; used by `lint_length`.
- `pub const MAX_WORDS: usize` — the most words a note should hold, for every kind without a limit of its own.
- `pub const CONCEPT_MAX_WORDS: usize` — for a module, crate or type note, which explains its subject and lists every item with its whole comment.
- `pub const INTEGRATION_MAX_WORDS: usize` — for an integration note, which says what the package is and what each module takes from it.
- `pub fn max_words(kind: NoteKind) -> usize` — the most words a note of `kind` should hold. More is a warning.
- `const TOLERATED_EXTRA_SECTIONS: [&str; 7]` — sections hand-written vaults use in addition to the standard templates.
- `pub fn lint(text: &str, path: &str, kind: NoteKind, registry: &Registry, mode: Mode) -> Vec<Issue>` — lint one note. `path` is its vault-relative path.
- `lint_header` — the frontmatter, the title and the summary under it.
- `lint_sections` — the sections: their order, their names and whether each holds anything.
- `lint_see_also` — the `See also` section and the link it opens with.
- `fn lint_length(note: &Note, kind: NoteKind, push: &mut impl FnMut(&'static str, Severity, String))` — the length of the note, which only a warning asks to keep in bounds.
- `lint_links` — the links: no embeds, and each one resolves.
- `fn has_inline_tag(prose: &str) -> bool` — `#word` at a word boundary, where `word` starts with a letter.
- `fn has_markdown_link(prose: &str) -> bool` — `[text](target)`, ignoring wikilinks.
- `fn has_line_number_ref(line: &str) -> bool` — A code span such as `` src/lib.rs:42 `` or `` run.py:25-30 ``.
- `pub fn is_line_ref(span: &str) -> bool` — whether the text of a code span reads as a file with a line number: src/lib.rs:42, run.py:25-30. An address such as 127.0.0.1:8080 reads the same, so text copied from a comment into a note must be checked with this before it is put in backticks.
- `link_resolution_rate` — share of wikilinks across `notes` that resolve, from 0.0 to 1.0.

And 2 more items.

## Depends on

- [[Note Module]] — uses `Note`, `extract_links`, `parse`, `section`
- [[NoteKind]] — uses `NoteKind`, `sections`
- [[Registry]] — uses `Registry`, `resolve`

## Used by

- [[Sync Module]] — from `finish`, `render_drafts`
- [[Words Module]] — from `path_span`, `span`
- [[codelore]] — from `note_style_skill_follows_the_lint`
- [[Doctext Module]] — from `clean_line`
- [[Submit Module]] — from `faults`
- [[Explain Module]] — from `label`
- [[Test Notes Module]] — from `code`

## Tested by

11 tests inline in `crates/cw-vault/src/lint.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cw-vault --lib lint::
cargo test -p codelore --test plugins
```

## What the tests protect

The inline tests lint small notes held in the test file. They hold in place that a well formed note passes with no issue, and that structure problems are flagged. A concept note must explain before it lists, and its test sections come after `Used by`. A longer note is accepted when it explains. The word limit of each kind is checked, with suite and workflow notes sharing the concept limit. Banned constructs (callouts, checklists, inline tags, Markdown links, line numbers in code) are flagged outside code and left alone inside it. Tolerant mode lowers structure issues to warnings, but a broken link stays an error. An index note must link up first. The Mermaid placement warning is checked for flow, workflow, operations and concept notes. The link resolution rate is counted, and `is_line_ref` tells a file with a line number from other code spans.

One test of the `codelore` crate, in [[Tests of codelore]], reads the Codex note style skill. It checks that the skill lists the section template of every kind that has one, the minimum and maximum word counts, the limits of the kinds with their own, and the rule about Mermaid diagrams. A change here that is not copied into the skill fails it. The other tests of that file check the plugins, hooks and skills, and do not reach this module.

Unprotected: the exact word count at each limit, and the extra section names that tolerant mode accepts.

## Gotchas

- An unresolved link is always an `Error`, even in tolerant mode.
- `is_line_ref` also matches an address such as a host and port. Text copied from a comment must pass this check before it goes in backticks, or the note fails the lint.
- Inline code is stripped before the tag and link checks, so a code span can hold `#word` safely.
- Length limits differ by kind: the smallest for most kinds, a large one for module, crate, type, suite and workflow notes, a middle one for integrations. Exceeding them is only a warning.
- Mermaid diagrams outside a flow, workflow or operations note give a warning in strict mode only.
- The note-writing skills follow these rules by hand. A test in the `codelore` crate checks that the Codex style skill and the lint agree on templates and limits. The Claude Code skill is not checked against the lint by a test.

## See also

- [[_index]]
- [[cw-vault]]
