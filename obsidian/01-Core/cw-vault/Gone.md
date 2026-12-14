---
tags: [core, cw-vault]
---

# Gone

> Why a note is still in the vault although what it describes is gone from the repository.

## What it does

When the code a note describes is deleted, the note does not always leave the vault at once. A note that holds written work could lose that work. `Gone` is the reason a note was kept. The manifest stores it on the note's entry, so the next sync and the app both know why the note is still there.

## Source

- `crates/cw-vault/src/manifest.rs` — definition of `Gone`

## How it works

The four values:

- `Pending`: the note waits in a retire proposal for its owner's decision.
- `History`: the owner chose to keep it as history. It is never proposed again.
- `Uncommitted`: the deletion of what it describes is not committed yet. A deleted file may still come back.
- `Unsaved`: git could not bring the note back, because it is untracked or changed since its last commit.

The verdict functions in [[Gone Module]] choose a value. Approving a retire proposal deletes a note only if it is `Pending`. Rejecting a proposal, or listing a note under keep, turns it into `History`.

A note with any of these values is in the vault but not in the wiki: `live_notes` in [[VaultMeta]] counts only notes whose `gone` is empty, and the waiting queue skips them.

## Items

Declared as `pub enum Gone`.

## Used by

- [[Gone Module]] — from `Hand`, `Verdict`
- [[cw-wiki]] — from `kept_gone`
- [[Generate Module]] — from `KeptGone`
- [[Sync Module]] — from `choose_leaving`
- [[Health Module]] — from `gone_detail`
- [[Query Module]] — from `NoteInfo`
- [[NoteEntry]] — from `NoteEntry`

## Tested by

9 tests inline in `crates/cw-vault/src/manifest.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/proposals.rs`, `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`
- and 8 more

```sh
cargo test -p cw-vault --lib manifest::
cargo test -p cw-server --test api
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

Inline tests save a note that is gone and load it back, and load an older line written before the field existed. So a kept note keeps its reason across saves, and a manifest from an older version still opens.

The pipeline tests of [[Tests of cw-wiki (pipeline.rs)]] drive the values through a real sync: a note about deleted code waits in one retire proposal, approving deletes all but the notes left out, rejecting keeps every note as history, written work waits until the deletion is committed, a note nobody wrote in goes at once, and a note git cannot bring back stays. The briefing tests check that a note waiting to be retired is not counted as a note of the wiki, and the API tests check that the value reaches the answers the app reads.

Unprotected: that each value is shown the same way everywhere. A new fifth value would load and save fine and fall into no branch of the tests until someone adds one.

## Gotchas

- `History` is final: a note with it is not judged again and its links are left alone.
- `Uncommitted` and `Unsaved` are not decisions. A later sync can change them once the deletion is committed or the note is saved in git.

## See also

- [[_index]]
- [[Manifest Module]]
