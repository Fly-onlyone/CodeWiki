---
tags: [core, cw-vault]
---

# NoteKind

> What a note documents.

## What it does

Names the kind of thing a note documents: home, index, flow, concept, pattern, integration, operations, glossary, decision, suite or workflow. A suite note describes the tests of one crate, package or folder. A workflow note describes one GitHub Actions workflow file. The kind decides which sections the note has, in which order, and which of them an agent writes. The linter and the explanation tools both ask it.

## Source

- `crates/cw-vault/src/note.rs` — definition of `NoteKind`

## How it works

`sections` returns the heading list of the kind in required order. Every heading is optional, because the writer leaves empty ones out, but the order is fixed. A concept note opens with `What it does` and puts the walk-through before the item list. It lists `Tested by` after `Used by`, then the tests section. A workflow note opens with `What it checks`, then has the rules' `Source`, `Triggers` and `Jobs`, then `When it fails` and `Run it locally`. It has no `Tested by`.

`agent_sections` returns the part an agent writes. For a concept it is the purpose, the walk-through, what the tests protect and what can go wrong. For a suite it is what it protects, how it works and the gotchas. For a workflow it is what it checks, when it fails and how to run it locally. Rules write every other section from facts in the code. `explainable` is true when that list is not empty. `fact_fences` says that in a flow or operations note the code blocks of `How it works` are facts that rules write inside an agent's prose section. For no other kind or heading is a code fence a fact. `from_file_name` maps `_HOME.md` and `_index.md` to their kinds; other file names have no implied kind.

## Items

Declared as `pub enum NoteKind`.

Members:

- `pub fn sections(self) -> &'static [&'static str]` — section headings in required order. Empty sections are omitted by the writer, so every heading is optional but order is fixed.
- `pub fn agent_sections(self) -> &'static [&'static str]` — the sections of a note of this kind that a coding agent writes: what the thing is for, how it works, what can go wrong. Rules cannot know those. Every other section states a fact read from the code, and rules write it. Empty for a kind no agent explains.
- `pub fn explainable(self) -> bool` — whether a coding agent may explain a note of this kind.
- `pub fn fact_fences(self, heading: &str) -> bool` — whether the fenced code blocks of the section `heading` are facts: the diagram of a flow, the commands of an operations note. Rules write them, inside a section whose prose is the agent's.
- `pub fn from_file_name(name: &str) -> Option<Self>` — kind implied by a note's file name, for map notes.

## Depends on

- [[Note Module]] — uses `GOTCHAS_SECTION`, `TESTED_BY_SECTION`, `TESTS_SECTION`, `WHAT_IT_DOES_SECTION`

## Used by

- [[cw-wiki]] — from `a_run_counts_the_notes_no_agent_has_explained`, `a_swift_axaml_repository_is_mapped_at_file_level`, `every_explainable_note_splits_and_joins_to_itself`, `explain_all`
- [[Lint Module]] — from `lint`, `lint_header`, `lint_length`, `lint_lines`
- [[Explanations Module]] — from `Brief`, `Waiting`, `agent_sections`, `brief`
- [[codewiki]] — from `has_template`, `skill_describes_the_sections_and_the_numbers`, `skill_explains_the_notes_about_ci`, `skill_explains_the_notes_about_tests`
- [[Submit Module]] — from `explained`, `review_section`, `sections`, `submit`
- [[Query Module]] — from `NoteInfo`, `agent_view`, `info`
- [[Explanation Module]] — from `extract`, `weave`
- [[Adopt Module]] — from `adopt_existing`, `adopted_kind`

## Tested by

11 tests inline in `crates/cw-vault/src/note.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`, `crates/cw-wiki/tests/pipeline/testing_notes.rs`
- and 1 more

```sh
cargo test -p cw-vault --lib note::
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The inline tests of [[Note Module]] pin the templates: the sections each kind has, which of them an agent writes, that every agent section is also a section of its kind and never `See also`, that a concept opens with its purpose and lists its tests after its users, and that a suite and a workflow have sections of their own. They also check that a suite and a workflow have no fenced facts, that a workflow has no `Tested by`, and that the kinds are written as `suite` and `workflow`.

In [[Tests of codewiki]], the plugin tests match `has_template` against every kind, so a new kind does not compile there until it is sorted in. They check that the skills carry the section template of each kind, its word limits, and every agent section of every explainable kind. A section renamed here fails those tests until the skills follow.

The pipeline, queue, brief and submit tests of [[Tests of cw-wiki (pipeline.rs)]] and [[Tests of cw-wiki]] build real notes of each kind. They check that every explainable note splits and joins to itself, that a brief lists a concept's agent sections (the tests section only when a test reaches the code), that a section outside the kind is refused, and that a command block is accepted in a workflow note's `Run it locally` but refused in the guide's `How it works`. The tests about testing notes check that suite notes and the `Testing` note are explainable and wait as never explained, and that a concept's tests section goes when its tests go while its other agent sections stay.

Unprotected: the snake case names written into `notes.jsonl` for the other kinds, and `from_file_name` for names other than the two map files.

## Gotchas

- Home, index, glossary and decision notes have no agent sections. No agent explains them.
- `See also` is never an agent section, and every agent section is also in the kind's own section list. A test checks both.
- A flow has no `Items` section, and flow and operations notes share one section list.
- Pattern notes use `Why` and `Don't` as the agent's sections, and integrations use `What it does`, `Wire-up`, `Auth mode` and `Gotchas`.
- `What the tests protect` is an agent section of every concept, but a note has it only when a test reaches its code. The entry's `tested` flag decides that.
- The serialized name is snake case, so a new kind changes `notes.jsonl`.

## See also

- [[_index]]
- [[Note Module]]
