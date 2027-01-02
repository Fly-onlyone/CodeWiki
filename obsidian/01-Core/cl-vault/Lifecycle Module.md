---
tags: [core, cl-vault, module]
---

# Lifecycle Module

> Note lifecycle: what may be done to a note given its state on disk.

## What it does

Decides what the updater may do to a note, based on the note's state on disk. CodeLore rewrites notes when code changes, but a note that a person edited must not be overwritten, and a note that an agent explained must keep its explanation. This module holds those rules in two small functions: `state` classifies a note, and `action` turns the state into a decision.

## Source

- `crates/cl-vault/src/lifecycle.rs` — module `cl_vault::lifecycle`

## How it works

`state` takes the manifest entry ([[NoteEntry]]), the current file text (if any) and a flag saying whether a cited source changed.

- No file: `Missing`. This wins over everything, even over a gone note.
- The entry says what it describes is gone: `Gone`.
- A note counts as edited when its origin is `Adopted`, or when the hash of its body differs from the hash CodeLore stored (`body_hash` in [[Manifest Module]]).
- Edited or not, crossed with source changed or not, gives `Generated`, `Stale`, `HumanEdited` or `HumanEditedStale`.

`action` takes the entry, the state and the hash of the inputs a rewrite would use now:

- `Missing` gives `Regenerate`.
- `Generated` or `Stale`: if the input hash is unchanged, `Keep`. Otherwise, if an agent explained the note, `Merge`: write the rule-made sections and keep the agent's. Otherwise `Regenerate`.
- `HumanEdited` and `Gone` give `Keep`. A gone note is handled for the whole vault at once, not note by note.
- `HumanEditedStale` gives `Keep` if the inputs are unchanged or were rejected before. Otherwise `Propose`: the new text waits as a proposal for a person to review.

## Items

- `pub enum NoteState` — public enum; used by `NoteInfo`, `Run::apply_action`, `action`, `state`.
- `pub enum Action` — what the updater should do with a note.
- `pub fn state(entry: &NoteEntry, disk: Option<&str>, sources_changed: bool) -> NoteState` — classify a note. `disk` is the current file text, if the file exists. `sources_changed` is true when any cited source hash differs from the manifest.
- `pub fn action(entry: &NoteEntry, state: NoteState, new_input_hash: &str) -> Action` — decide the action. `new_input_hash` is the hash of the inputs a regeneration would use now.

## Depends on

- [[Manifest Module]] — uses `body_hash`
- [[NoteEntry]] — uses `NoteEntry`

## Used by

- [[cl-wiki]] — from `apply_action`, `sync_note`
- [[Query Module]] — from `NoteInfo`, `info`
- [[Health Module]] — from `doc_drift`

## Tested by

5 tests inline in `crates/cl-vault/src/lifecycle.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/submit.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/links.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`

```sh
cargo test -p cl-vault --lib lifecycle::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
```

## What the tests protect

The inline tests are pure: they build a manifest entry in memory and call `state` and `action`. They hold in place that:

- A note whose subject is gone is `Gone` for any origin and any text, and `Keep` for any input, except that a missing file is `Missing`, the stronger fact.
- The states are told apart. A CRLF copy of the body is still generated, and an adopted note counts as edited.
- A note a person edited is never given `Regenerate`.
- An unchanged input keeps a note. A changed one regenerates it, merges it when an agent explained it, or proposes when a person edited it, unless that input was rejected before.
- An explained note that was then changed by hand gets a proposal, not a merge.

The pipeline tests run the same decisions through a real sync: a second run writes nothing, a source change rewrites only the affected notes, a hand-edited note gets a proposal and stays untouched, and an adopted note is never overwritten. The tests of moved and removed code add that a note whose subject is gone is left as it is while it is kept, and that the note of a renamed crate that its owner edited keeps the owner's text and gets a proposal.

The explanation tests check that a sync leaves an explained note alone, and that an explained note its owner edited gets a proposal. The briefing test reads a note waiting to be retired as gone. The health tests use notes only as setup for the drift report. The test-file tests only index a repository to read the test map, dead code and the security scan, and check no note state.

Unprotected: that `Merge` really keeps the agent's text. The weave and pipeline tests hold that.

## Gotchas

- An adopted note counts as human-edited even if untouched since adoption. It is never regenerated.
- Line endings do not make a note edited. A body with CRLF line endings still counts as `Generated`.
- A human-edited note is never given `Regenerate`. A test checks this for every state and input.
- `rejected_inputs` remembers inputs whose proposals a person turned down, so the same proposal does not come back.
- A note whose subject is gone is left alone: `Gone` is `Keep` for any input. But if its file is missing too, the state is `Missing`, and the note is regenerated.
- `Merge` applies only to notes that were not touched by hand after an agent explained them. A hand edit after that turns the case into `Propose`.
- `sources_changed` is only about sources the note cites. Whether a kept agent section is still valid is decided apart, in the note's `behind` lines, not here.

## See also

- [[_index]]
- [[cl-vault]]
