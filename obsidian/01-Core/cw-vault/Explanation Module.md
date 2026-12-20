---
tags: [core, cw-vault, module]
---

# Explanation Module

> Who writes which part of a note, and how the two parts are put together.

## What it does

A CodeLore note has two authors. Rules write the facts from the code: where the thing is, its items, what it depends on. A coding agent writes the explanation: what the thing is for, how it works, what can go wrong. This module says which sections are the agent's, through [[NoteKind]], and puts the two parts together into one note.

It works in two directions. When an agent sends its text, the text goes into the note on disk. When the code changes and rules write the note again, the agent's text must survive into the new note. Both use the same function, `weave`, so the facts stay fresh and the explanation stays. Its callers are [[Explanations Module]] and [[Generate Module]]. The pictures of a note are not woven here: [[Explanations Module]] stores them in their own file, found with `cw_illustrate::file_for`.

## Source

- `crates/cw-vault/src/explanation.rs` — module `cw_vault::explanation`

## How it works

`weave` takes a base note, the agent's sections and the note's kind. The base depends on the caller:

- `submit` in [[Explanations Module]] weaves into the note on disk, after it has checked each section, the pictures and the lint rules. For a note its owner edited, the same woven text becomes a proposal instead of being written.
- `weave_kept` in [[Generate Module]] weaves into the fresh draft that rules just wrote, when a sync finds that the code under an explained note changed. It also keeps sections such as `Gotchas` that rules never write.

Inside `weave`:

1. A kind with no agent sections, such as a glossary or decision note, gets the base back untouched.
2. Text under a heading the kind no longer has is "homeless". Its heading goes into `folded`, and the text is added to the first section the agent wrote, or else to the kind's first agent section.
3. `split` in [[Note Module]] cuts the base into its head (frontmatter, title, summary) and its `##` sections.
4. Each agent section replaces the body of the base section with the same heading. A section the agent did not send keeps the base's text.
5. In the `How it works` of a flow or operations note, the code blocks are facts: the diagram or the commands. The base's blocks stay first, and only the agent's prose follows them.
6. A section the base lacks goes before the first section that the kind's template places after it.
7. `join` puts the note together again. `written` lists the sections that now hold agent text, in template order.

`extract` goes the other way: it reads the agent's sections out of a note, without those fact blocks. `brief` uses it to show an agent its current text.

## Items

- `fn fences(body: &str) -> Vec<String>` — the fenced code blocks of a section's body, each with its fences, in their order.
- `fn prose(body: &str) -> String` — A section's body without its fenced code blocks.
- `pub fn extract(text: &str, kind: NoteKind, headings: &[String]) -> Vec<Section>` — the sections of the note `text` that an agent wrote: those under the `headings` the manifest records for it. In a section whose code blocks are facts, only the prose is the agent's. A heading that is no section of `kind` any more is still returned: the text is the agent's, and `weave` finds it another place.
- `pub struct Woven` — A note woven from a rule-written one and an agent's sections.
- `pub fn unlink_dead(text: &str, alive: impl Fn(&str) -> bool) -> String` — `text` with every wikilink that leads nowhere turned into plain words: the link's alias, or the name it pointed at. `alive` says whether a link's target leads to a note. A note an agent linked to may be gone when rules write the note again, and a dead link would fail the vault's check. Code is left as it is.
- `pub fn rename_links(text: &str, renamed: impl Fn(&str) -> Option<String>) -> String` — `text` with every wikilink to a note that took another name pointed at that name. `renamed` gives the new name of a link's target, or `None` for a note that kept its name. A heading or an alias after the name stays, and so does code.
- `enum Fate` — what becomes of one wikilink.
- `fn rewrite_links(text: &str, fate: impl Fn(&str) -> Fate) -> String` — `text` with each wikilink outside code given its fate, which `fate` chooses from the name the link targets.
- `pub fn weave(base: &str, agent: &[Section], kind: NoteKind) -> Woven` — weave the note `base` with the sections an agent wrote. The head (frontmatter, title, summary) and every section that is not the agent's come from `base`, to the letter. An agent section the agent did not write keeps the text of `base`. In a section whose code blocks are facts, the blocks of `base` come first and the agent's prose after them. A section `base` lacks takes the place the kind's template gives it. A kind the agent owns no section of gets `base` back.

## Depends on

- [[NoteKind]] — uses `NoteKind`, `agent_sections`, `fact_fences`, `sections`
- [[Note Module]] — uses `join`, `split`
- [[Section]] — uses `Section`

## Used by

- [[cw-wiki]] — from `every_explainable_note_splits_and_joins_to_itself`, `explain`
- [[Submit Module]] — from `explained`, `submit`
- [[Explanations Module]] — from `brief`
- [[Generate Module]] — from `weave_kept`
- [[Gone Module]] — from `after_removal`

## Tested by

9 tests inline in `crates/cw-vault/src/explanation.rs`.

- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`

```sh
cargo test -p cw-vault --lib explanation::
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The inline tests call `weave`, `extract`, `unlink_dead` and `rename_links` on small notes. They hold in place that the agent's sections take their places while the facts stay as the base has them, that the facts can change under an explanation that stays, and that a diagram inside an agent section is a fact and remains first. Text under a heading the kind lost is found and placed in another section, and a section the template does not know, such as one the owner added, stays. A link that leads nowhere becomes plain words. A link to a renamed note takes the new name, with its heading, alias or leading `!`; a link in code is left alone. Code blocks and prose are told apart.

The pipeline tests of [[Tests of cw-wiki (pipeline.rs)]] run the whole sync on fixture repositories and check through it:

- A code change refreshes the facts and keeps the explanation and its picture, and the note is marked behind until an agent writes again. A change the rules do not show marks it behind too.
- A new way of writing the facts keeps the explanation without marking it behind.
- A note edited by hand gets a proposal with the new facts, the explanation and the owner's line.
- A link of the agent's to a removed note becomes plain words, and the note records why it is behind.
- A section the kind lost moves and its picture goes.
- A deleted explained note is written by rules again, without the explanation.
- An explained note keeps its place when ranking would drop it.
- When a package is renamed, a link to its note follows the new name.

Unprotected: the backtick rule for a span opened with two backticks, and a blank agent section.

## Gotchas

- Even with nothing new to put in, `weave` sends an explainable note through `split` and `join`. Blank lines are evened out and empty sections dropped. A test in [[cw-wiki]] checks that every explainable note splits and joins to itself.
- Which sections hold agent text comes from the headings the manifest (CodeLore's record of each note) stores for it, not from the kind. A section that still holds rule text is not read back, so rule text is never kept as an explanation.
- Text is never dropped for want of a place. When a section moves, [[Generate Module]] records a reason that keeps the note marked behind until an agent writes it again. The text goes into the first section the agent wrote, or the kind's first agent section.
- A blank agent section is skipped and the base's text stays. Sending one cannot clear a section. `submit` refuses an empty text outright.
- In a section whose code blocks are facts, `weave` drops any code block the agent sent. A block the base leaves open is closed at the end of its section.
- `weave` does not decide whether a note is behind. `submit` does that after the weave, from the files the kept sections were written from.
- `unlink_dead` runs only on a sync. On a submit, a link to a missing note is refused instead.
- `unlink_dead` finds inline code by counting single backticks on a line. A link inside a span opened with two backticks may be unlinked. Fenced blocks are never touched.

## See also

- [[_index]]
- [[cw-vault]]
