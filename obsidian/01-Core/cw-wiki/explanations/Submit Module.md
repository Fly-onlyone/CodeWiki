---
tags: [core, cw-wiki, module]
---

# Submit Module

> Taking what an agent wrote for a note, one check after another.

## What it does

This module takes what a coding agent wrote for one wiki note and decides whether it may be saved. It checks the text, weaves it into the note without touching the sections CodeLore writes, saves the pictures, and records what the explanation was written from. That record lets CodeLore later tell when an explanation is behind the code. The result is an `Outcome`: saved, issues to fix, a request to read again or to sync, or a proposal for the owner.

## Source

- `crates/cw-wiki/src/explanations/submit.rs` — module `cw_wiki::explanations::submit`

## How it works

`submit` loads the metadata with `load_for_change`, so a wiki written by a newer CodeLore is refused. It finds the note and refuses kinds that cannot be explained. `check_base` compares the base hash the agent sent with the body on disk. A mismatch gives `Changed`; a file gone or code changed since the last sync gives `SyncFirst`.

The `Review` checks follow. `sections` allows only the sections an agent owns in that kind of note, and rejects a duplicate, an empty text, more than the word cap, a `#` or `##` heading, an unclosed code fence, and code blocks in a section of facts. The tests section is refused when no test reaches the code. `weave` merges the sections. `faults` runs the strict lint and reports only faults that were not there before. `pictures` checks each picture, one per section, and keeps old pictures of sections not resent.

If there are issues, they are returned. If the note was adopted or edited by its owner, `file_proposal` creates a proposal and writes nothing else.

Otherwise `Undo::take` copies the old pictures file and the whole metadata, then the note is written and `record` stores the pictures, the body hash and the hashes of what the explanation was written from. The metadata is saved last. If `record` or the save fails, `Undo::apply` writes the old note text back, restores or removes the pictures file, saves the old metadata, and the original error is returned. Without this, a note whose file changed but whose record did not would look edited by hand, and every later write of it would wait for its owner as a proposal. On success `Saved` reports the waiting notes and the sections kept from before that stand on changed files.

## Items

- `fn review_section(kind: NoteKind, written: &Written, issues: &mut Vec<String>)` — what is wrong with the text for one section, before it is woven in.
- `pub(super) fn agent_name(model: Option<&str>) -> String` — the name an agent gave itself, fit to be stored and shown.
- `struct Review<'a>` — A submission and the note it is for, as the checks read them.
- `pub fn submit(root: &Path, path_or_name: &str, submission: &Submission) -> Result<Outcome>` — take what an agent wrote for the note at vault path or name `path_or_name`: check it, weave it into the note, save its pictures and record what it was written from. See `Outcome` for what can come of it. The search index is the caller's to refresh after `Saved`.
- `struct Undo` — the state a submission changes, kept so that a submission whose record cannot be saved puts it all back: the note's pictures and the record.
- `check_base` — the note as it is on disk, when the agent wrote from it and the code under it has not changed since the last sync; else the answer to send.

And 1 more private item with no comment.

## Depends on

- [[Explanations Module]] — uses `MAX_READ`, `MAX_SECTION_WORDS`, `Outcome`, `Submission`
- [[cw-illustrate]] — uses `MAX_PICTURES`, `file_for`, `review`, `serialize_pictures`
- [[VaultMeta]] — uses `VaultMeta`, `load_for_change`, `registry`, `save`
- [[NoteKind]] — uses `NoteKind`, `agent_sections`, `explainable`, `fact_fences`
- [[Explanation Module]] — uses `Woven`, `weave`
- [[Manifest Module]] — uses `Explained`, `body_hash`
- [[Note Module]] — uses `TESTS_SECTION`, `split`
- [[Proposal Module]] — uses `Offer`, `create_agent`

## Used by

- [[Explanations Module]] — from `approve_keeping_by`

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

The explanation tests check the submit path end to end on fixture wikis. They hold in place what is refused and why (each fault named, nothing written), the base check, the sync-first answer when code changed, files with CRLF line endings and raw-byte hashes, pictures that follow the sections sent, and the tests section being allowed only where tests reach. They hold that a note its owner edited becomes a proposal, that the library never approves it, and that a fault the owner wrote is not held against the agent. A submit that sends only some sections leaves the note behind, with a message that names the files, and naming them in `read` clears it. One test breaks the save of the registry file and checks that the submit fails with the note, its pictures file and its record exactly as they were, and that the same submission goes through once the save works.

The briefing test submits one section and checks the line about waiting notes. The health test sends one agent section and checks that documentation drift looks only at that section: the rules' own sections, build output the scan skips and a note path in the vault raise no dead path, while a real dead path in the agent's text does. The plugin test only reads skill text. The pipeline tests for moved and gone notes weave an explanation by hand with a test helper and never call `submit`; they test what a later sync does with the result.

Unprotected: the exact wording of most issue messages, and the undo for a failure while writing the note file or the pictures file. A crash between the note write and the metadata save is not tested either.

## Gotchas

- A submit must name the files read beyond the note's sources; a later change to one marks the explanation behind.
- A section sent again without a picture loses its picture; the pictures of sections not sent stay.
- Files named as read that are gone are not recorded, and kept sections are not marked as written from them.
- A failed save is an error, not an `Outcome`, and the note is put back. The undo is best effort: each step is tried whatever the others do, and only the first error is returned.
- The agent name is cut to 80 characters with control characters removed.
- The search index is not refreshed here; the caller does it after `Saved`.

## See also

- [[_index]]
- [[cw-wiki]]
