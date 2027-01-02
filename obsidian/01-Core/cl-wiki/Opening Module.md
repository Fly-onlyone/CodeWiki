---
tags: [core, cl-wiki, module]
---

# Opening Module

> The sentence under a note's title, taken from its explanation.

## What it does

Rules give every note one sentence. Where the code has a doc comment or a manifest a description, it is the author's. Where it has none, rules can say only what the thing is in the code (`AcpThread` struct defined in `acp_thread` with 219 methods), which tells a newcomer nothing. When a coding agent explained such a note, the first sentence of its `What it does` takes that place. A sentence of the author's stays, and so does every line of a note nobody explained.

The sentence is derived: it is put in again whenever rules or an agent write the note, so it never says something else than the explanation.

## Source

- `crates/cl-wiki/src/opening.rs` — module `cl_wiki::opening`

## How it works

1. `Run::propose_change` in [[cl-wiki]] and `submit` in [[Submit Module]], and 1 more, call `lead`. `lead` calls `place`, then `explanation`, then `says_only_the_kind`. `explanation` calls `split` in [[Note Module]], then `opening`. `says_only_the_kind` calls `shape`.
2. `Run::propose_change` in [[cl-wiki]] and `submit` in [[Submit Module]] call `taken`. `taken` calls `place`, then `explanation`.
3. `Run::apply_action` in [[cl-wiki]] calls `settle`. `settle` calls `place`, then `lead`.
4. `Run::propose_change` in [[cl-wiki]] calls `keep`. `keep` calls `place`, then `says_only_the_kind`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `const WHAT: &str` — the section whose first sentence opens the note.
- `const MAX_CHARS: usize` — A sentence longer than this, in characters, is no title line.
- `pub(crate) fn says_only_the_kind(sentence: &str) -> bool` — the sentences rules write when they know nothing but the kind of a thing, with each code span as `` and each number as 0. `render::summary` and `filemap` write them; a test there holds each of theirs against this.
- `fn shape(text: &str) -> String` — `text` with nothing in its code spans, and 0 for each number.
- `fn opening(explanation: &str) -> Option<String>` — the first sentence of an explanation as the line under a title: one sentence of plain text, its links as words. `None` when the explanation opens with something else, such as a list, or with too long a sentence.
- `fn place(text: &str) -> Option<std::ops::Range<usize>>` — where the sentence under the title of the note `text` is: its one line that starts with `> ` right after the title, without the mark and the line's end.
- `fn explanation(text: &str, written: &[String]) -> Option<String>` — the explanation of what the note is for, when an agent wrote it: `written` are the sections that are an agent's.
- `pub(crate) fn taken(text: &str, written: &[String]) -> bool` — whether the sentence under the title of `text` was taken from its explanation.
- `pub(crate) fn lead(text: &str, written: &[String], always: bool) -> String` — the note `text` with the first sentence of its explanation under its title, where a rule could say only the kind of the thing there, or where `always` says so: the sentence there came from the explanation before. Nothing else changes, not even a line's end.
- `pub(crate) fn settle(text: &str, draft: &str, written: &[String]) -> String` — the note `text`, which nobody edited, with the sentence it should have: the one of `draft`, what rules write now, or its explanation's where that says only the kind. An explanation that no longer opens with a sentence, or whose link was renamed, leaves none of the old one.
- `pub(crate) fn keep(proposed: &str, current: &str) -> String` — what is proposed to the owner of the note `current`, whose sentence is theirs: it stays where rules could say only the kind of the thing.

And 1 more private item with no comment.

## Depends on

- [[Explanation Module]] — uses `unlink_dead`
- [[Note Module]] — uses `split`
- [[Doctext Module]] — uses `first_sentence`

## Used by

- [[cl-wiki]] — from `apply_action`, `propose_change`
- [[Submit Module]] — from `submit`
- [[Generate Module]] — from `weave_kept`

## Tested by

5 tests inline in `crates/cl-wiki/src/opening.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- and 9 more

```sh
cargo test -p cl-wiki --lib opening::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test health
```

## See also

- [[_index]]
- [[cl-wiki]]
