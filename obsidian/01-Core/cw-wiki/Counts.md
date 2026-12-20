---
tags: [core, cw-wiki]
---

# Counts

> How many notes wait for an agent.

## What it does

A set of numbers that says how many notes wait for a coding agent, and why. One number counts notes whose explanation may be out of date. One counts notes no agent has explained yet. One counts notes that are explained and up to date but still lack the section about their tests. The session briefing and the queue use it to tell the agent how much work waits. It is defined in [[Explanations Module]].

## Source

- `crates/cw-wiki/src/explanations.rs` — definition of `Counts`

## How it works

`Counts` has three fields. `behind` counts notes that were explained, but a file the explanation was written from has changed since. `unexplained` counts notes written by rules only. `incomplete` counts notes that are explained and current but lack the tests section that a test-reached note needs. `total` adds all three.

`waits` decides whether one note waits, and why (`Why::Behind`, `Why::Unexplained` or `Why::Incomplete`). It is the single rule of the queue, and a sync uses it too, so the sync report and the queue name the same notes. `all_waiting` collects the waiting notes in the order behind, never explained, incomplete. `count` builds the numbers from that list, and `waiting_counts` does it for a whole repository's vault.

`queue` also carries a `Counts` in its `waiting` field, counted over the whole vault, not only the notes that fit the filter. A saved submission reports the new `Counts` too, so the agent sees how many still wait.

The `incomplete` field is left out of the serialized form when it is zero, so output for a repository with no such notes looks as it always did.

## Items

Declared as `pub struct Counts`.

Members:

- `pub fn total(self) -> usize` — public method, returns `usize`.

## Depends on

- [[Explanations Module]] — uses `is_zero`

## Used by

- [[cw-wiki]] — from `a_submission_is_woven_into_the_note_and_recorded`, `a_sync_counts_as_waiting_only_what_the_queue_lists`, `a_wiki_behind_the_code_with_no_note_waiting_orders_a_sync`, `an_explained_tested_note_without_the_section_about_its_tests_waits_as_incomplete`
- [[Explanations Module]] — from `Outcome`, `Queue`, `count`, `fits_all`
- [[Briefing Module]] — from `brief_for`, `waiting_parts`

## Tested by

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`
- and 3 more

```sh
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests hold that the counts and the queue agree: what `waiting_counts`, a sync report, the queue and a saved submission report all come from the same rule. They check the three reasons one by one: a tested note that was explained without a tests section counts as incomplete, writing that section alone clears it, a note behind the code that also lacks the section counts as behind, and the order is behind, never explained, incomplete. They check that the count covers the whole vault even when the queue is narrowed or notes are claimed, and that a hand-edited note does not count: the sync report and the queue name the same notes, so a note no agent can write is never announced as waiting. A saved submission reports the numbers as they are after it, and a note that is written again and lists its files clears the behind count. The note-moving tests show that an explained note that follows its subject to a new place is counted as behind, with the reason recorded, until an agent writes it again. A note kept after its code is gone is left out of the queue.

The briefing tests show the numbers reach the session briefing, with the line about notes that lack the tests section only when some do. The plugin tests check that the texts the plugin gives agents match the backend's limits and reasons. The health tests only use a submit as setup, and check drift, not counts.

Left unprotected: `total` is only reached through these paths, with no test aimed at its sum alone. The test that makes a submit fail while saving its record checks the note and the record, not the counts.

## Gotchas

- A note only counts as waiting when nobody edited it. `untouched` checks that its origin is generated and that its body hash still matches. A note its owner edited is not counted, because what an agent writes for it would only be a proposal, again on every run. A sync reports such a note apart.
- Notes whose kind cannot be explained are not counted.
- A note kept after the code it describes is gone (its `gone` mark is set) is not counted: it has nothing left to explain.
- A note that was explained, is up to date and has every section it needs is not counted.
- The tests section only counts as missing for a note that a test reaches. A note no test reaches is never incomplete.
- The count covers the whole vault, even when the queue was narrowed by a folder or a file list. Notes held by another agent are still counted here; they are only left out of the listed notes.

## See also

- [[_index]]
- [[Explanations Module]]
