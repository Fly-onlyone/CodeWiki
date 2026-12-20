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

11 tests inline in `crates/cw-vault/src/manifest.rs`.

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

The pipeline tests in `crates/cw-wiki/tests/pipeline/moves_and_gone.rs` drive the values through a real sync, with git where it matters:

- A note nobody wrote in goes with its subject at once.
- Without git, written work stays as `Unsaved` and nothing is deleted.
- Written work waits as `Uncommitted` until the deletion is committed, and returns to normal when the file comes back.
- Once the deletion is committed, a hand-edited note goes. An explained note is never deleted by a sync: it waits as `Pending` in one retire proposal, and approving it deletes the note and its pictures.
- A note edited after the last commit stays as `Unsaved`, and becomes `Pending` once committed.
- When a type moves between crates, its explanation moves with it. When the move has two possible ends, the old note is kept as `Unsaved` and nothing is carried.

The API tests check that a retire proposal is approved with chosen notes left out, and that a line of a newer kind in `notes.jsonl` does not hide the other notes. The briefing test checks that a note waiting to be retired is not counted as a note of the wiki, is read as gone, and gives one drift finding. The explanation tests do not set or check `Gone`; they reach it only through the entries they load and save.

Unprotected: that each value is shown the same way everywhere, and `History` after a rejected retire proposal, which no test here sets directly. A fifth value would load and save fine and fall into no branch of the tests until someone adds one.

## Gotchas

- `History` is final: a note with it is not judged again and its links are left alone.
- `Uncommitted` and `Unsaved` are not decisions. A later sync can change them once the deletion is committed or the note is saved in git.
- A note with any value is left out of `live_notes`, so it is not counted as a note of the wiki.

## See also

- [[_index]]
- [[Manifest Module]]
