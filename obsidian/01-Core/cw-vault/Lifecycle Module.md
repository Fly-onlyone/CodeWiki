---
tags: [core, cw-vault, module]
---

# Lifecycle Module

> Note lifecycle: what may be done to a note given its state on disk.

## What it does

Decides what the updater may do to a note, based on the note's state on disk. CodeWiki rewrites notes when code changes, but a note that a person edited must not be overwritten, and a note that an agent explained must keep its explanation. This module holds those rules in two small functions: `state` classifies a note, and `action` turns the state into a decision.

## Source

- `crates/cw-vault/src/lifecycle.rs` — module `cw_vault::lifecycle`

## How it works

`state` takes the manifest entry ([[NoteEntry]]), the current file text (if any) and a flag saying whether a cited source changed.

- No file: `Missing`. This wins over everything, even over a gone note.
- The entry says what it describes is gone: `Gone`.
- A note counts as edited when its origin is `Adopted`, or when the hash of its body differs from the hash CodeWiki stored (`body_hash` in [[Manifest Module]]).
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

- [[cw-wiki]] — from `apply_action`, `sync_note`
- [[Query Module]] — from `NoteInfo`, `info`
- [[Health Module]] — from `doc_drift`

## Tested by

5 tests inline in `crates/cw-vault/src/lifecycle.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/test_files.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-vault --lib lifecycle::
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test test_files
```

## What the tests protect

The inline tests are pure: they build a manifest entry in memory and call `state` and `action` for every case. They hold in place that:

- A note whose subject is gone is `Gone` for any origin and any text, `Keep` for any input, except that a missing file is `Missing`, the stronger fact.
- Every state is told apart: missing, generated, stale, human edited and human edited stale. A CRLF copy of the body is still generated, and an adopted note counts as edited.
- A note a person edited is never given `Regenerate`, for any state and input.
- An unchanged input keeps a note, a changed one regenerates it, merges it when an agent explained it, or proposes when a person edited it, unless that input was rejected before.

The pipeline tests (`crates/cw-wiki/tests/pipeline.rs`) run the same decisions through a real sync on a fixture repository: a second run writes nothing, a source change rewrites only the affected notes, and a hand-edited note gets a proposal and is left untouched. The explanation tests in `crates/cw-wiki/tests/explanations/submit.rs` check that a sync leaves an explained note alone. In `crates/cw-wiki/tests/health.rs`, one test saves an agent's text into a note, then checks that the drift report looks only at the agent's sections, not at what the rules wrote. `crates/cw-wiki/tests/briefing.rs` uses the states for stale wikis. `crates/cw-wiki/tests/test_files.rs` runs an update as setup and checks the test map, not notes.

Unprotected: that `Merge` really leaves the agent's text alone (the weave step's tests hold that), and a note edited by hand after an agent explained it, which is only `HumanEdited` and has no case of its own.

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
- [[cw-vault]]
