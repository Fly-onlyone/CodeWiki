---
tags: [core, cw-wiki]
---

# Counts

> How many notes wait for an agent.

## What it does

A pair of numbers that says how many notes wait for a coding agent to explain them. One number counts notes whose explanation may be out of date. The other counts notes no agent has explained yet. The session briefing and the queue use it to tell the agent how much work waits. It is defined in [[Explanations Module]].

## Source

- `crates/cw-wiki/src/explanations.rs` — definition of `Counts`

## How it works

`Counts` has two fields. `behind` counts notes that were explained, but a file the explanation was written from has changed since. `unexplained` counts notes written by rules only. `total` adds them.

`waits` decides whether one note waits. It is the single rule of the queue, and a sync uses it too (`pub(crate)`), so the sync report and the queue name the same notes. `all_waiting` collects the waiting notes, behind first. `count` builds the pair from that list: those marked `Behind` are counted as behind, everything else is unexplained. `waiting_counts` does this for a whole repository's vault. `queue` also carries a `Counts` in its `waiting` field, counted over the whole vault, not only the notes that fit the filter. A saved submission reports the new `Counts` too, so the agent sees how many still wait.

A sync applies `waits` to each note it finds behind. A note that waits is in the report's `behind`. A note its owner edited is not counted here, and the report lists it apart as `behind_edited`.

## Items

Declared as `pub struct Counts`.

Members:

- `pub fn total(self) -> usize` — public method, returns `usize`.

## Used by

- [[cw-wiki]] — from `a_submission_is_woven_into_the_note_and_recorded`, `a_sync_counts_as_waiting_only_what_the_queue_lists`, `a_wiki_behind_the_code_with_no_note_waiting_orders_a_sync`, `every_lists_all_waiting_notes_and_marks_the_claimed`
- [[Explanations Module]] — from `Outcome`, `Queue`, `count`, `fits_all`
- [[Briefing Module]] — from `brief_for`

## Gotchas

- A note only counts as waiting when nobody edited it. `untouched` checks that its origin is generated and that its body hash still matches. A note its owner edited is not counted, because what an agent writes for it would only be a proposal, again on every run. A sync reports such a note apart, as behind and edited by hand.
- Notes whose kind cannot be explained are not counted.
- A note kept after the code it describes is gone (its `gone` mark is set) is not counted either: it has nothing left to explain.
- A note that was explained and has no reason to be behind is not counted.
- The count covers the whole vault, even when the queue was narrowed by a folder or a file list. Notes held by another agent are still counted here; they are only left out of the listed notes.

## See also

- [[_index]]
- [[Explanations Module]]
