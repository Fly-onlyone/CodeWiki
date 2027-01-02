---
tags: [core, cl-vault]
---

# Section

> One `## ` section of a note: its heading text and its body.

## What it does

One `## ` section of a note: its heading text and its body. It is the unit that CodeLore and agents trade. An agent's explanation arrives as sections, and the weaver replaces matching sections of a note without touching the rest.

## Source

- `crates/cl-vault/src/note.rs` — definition of `Section`

## How it works

`Note::parse` in [[Note Module]] builds a list of sections while it reads lines, and trims each body. The `split` function does the same job with fewer rules and returns the head of the note plus its sections. `join` writes them back, leaving out a section whose body is empty.

## Items

Declared as `pub struct Section`.

## Used by

- [[Note Module]] — from `Note`, `join`, `parse`, `push_line`
- [[Submit Module]] — from `explained`, `pictures`, `sections`
- [[Explanation Module]] — from `extract`, `weave`
- [[Render Module]] — from `Doc`, `section`

## Tested by

11 tests inline in `crates/cl-vault/src/note.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/opening.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`, `crates/cl-wiki/tests/pipeline/testing_notes.rs`
- and 2 more

```sh
cargo test -p cl-vault --lib note::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

`Section` is plain data, so no test targets it. The inline tests of [[Note Module]] touch it through parsing. A note splits into sections and joins back to the same text. `parse` and `split` find the same sections. Windows line ends and a byte order mark read the same. A section with no body is left out by `join`, and a `## ` line inside a fenced block starts no section.

The pipeline tests of [[Tests of cl-wiki (pipeline.rs)]] check that every explainable note splits and joins to itself, so sections travel through a sync without change. The tests about testing notes show written sections surviving a sync: when the tests of a note go, its tests section is dropped and `How it works` and `Gotchas` stay as written. The tests in `crates/cl-wiki/tests/pipeline/unmapped.rs` weave a written section into a folder note and check only that the note keeps its place and text.

The explanation tests in `crates/cl-wiki/tests/explanations/submit.rs` and the queue tests use sections as the unit an agent sends and a note receives: a submit keeps the facts as the rules wrote them, replaces only the sections sent, refuses a heading that is not the agent's, and refuses a section sent twice or one with a `#` or `##` heading inside.

Unprotected: the difference between the two readers, `Note::parse` and `split`, on odd input such as a heading with trailing spaces or an unclosed fence.

## Gotchas

- The heading is stored without the `## ` marker, and the body without the heading line.
- A `## ` line inside a fenced code block is not a heading, so it never starts a section.
- Bodies are trimmed, so blank lines at the start or end of a section do not survive a round trip.

## See also

- [[_index]]
- [[Note Module]]
