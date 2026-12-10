---
tags: [core, cw-vault]
---

# Section

> `Section` struct defined in `cw_vault::note`.

## What it does

One `## ` section of a note: its heading text and its body. It is the unit that CodeWiki and agents trade. An agent's explanation arrives as sections, and the weaver replaces matching sections of a note without touching the rest.

## Source

- `crates/cw-vault/src/note.rs` — definition of `Section`

## How it works

`Note::parse` in [[Note Module]] builds a list of sections while it reads lines, and trims each body. The `split` function does the same job with fewer rules and returns the head of the note plus its sections. `join` writes them back, leaving out a section whose body is empty.

## Items

Declared as `pub struct Section`.

## Used by

- [[Note Module]] — from `Note`, `join`, `parse`, `push_line`
- [[Explanation Module]] — from `extract`, `weave`
- [[Render Module]] — from `Doc`, `section`
- [[cw-wiki]] — from `explain`
- [[Explanations Module]] — from `submit`

## Tested by

11 tests inline in `crates/cw-vault/src/note.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-vault --lib note::
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

`Section` is plain data, so no test targets it. The inline tests of [[Note Module]] touch it through parsing: a note splits into sections and joins again, `parse` finds the sections with the right heading and body, and a heading inside a fenced block starts none.

The pipeline tests of [[Tests of cw-wiki (pipeline.rs)]] check that every explainable note splits and joins to itself, so sections travel through a sync without change. The explanation tests use sections as the unit an agent sends and a note receives, including a section sent alone that leaves the others as they were.

Unprotected: that a body is trimmed at both ends. A test that keeps a leading blank line would not fail when the trim moves, because no test says the trim is a promise.

## Gotchas

- The heading is stored without the `## ` marker, and the body without the heading line.
- A `## ` line inside a fenced code block is not a heading, so it never starts a section.
- Bodies are trimmed, so blank lines at the start or end of a section do not survive a round trip.

## See also

- [[_index]]
- [[Note Module]]
