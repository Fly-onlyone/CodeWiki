---
tags: [core, cw-wiki, module]
---

# Submit Module

> Taking what an agent wrote for a note, one check after another.

## What it does

This module takes what a coding agent wrote for one wiki note and decides whether it may be saved. It checks the text, weaves it into the note without touching the sections CodeWiki writes, saves the pictures, and records what the explanation was written from. That record lets CodeWiki later tell when an explanation is behind the code. The result is an `Outcome`: saved, issues to fix, a request to read again or to sync, or a proposal for the owner.

## Source

- `crates/cw-wiki/src/explanations/submit.rs` — module `cw_wiki::explanations::submit`

## How it works

`submit` loads the vault, finds the note and refuses kinds that cannot be explained. `check_base` then compares the base hash the agent sent with the body on disk. A mismatch gives `Changed`, a file gone or code changed since the last sync gives `SyncFirst`.

The `Review` checks follow. `sections` allows only the sections an agent owns in that kind of note, rejects a duplicate, an empty text, more than the word cap, a `#` or `##` heading, an unclosed code fence, and code blocks in a section of facts. The tests section is refused when no test reaches the code. `weave` merges the sections. `faults` runs the strict lint on the result and reports only faults that were not there before, so an owner's old fault is not blamed on the agent. `pictures` checks each picture's section, one per section, the picture review and the total cap, and keeps old pictures of sections not resent.

If there are issues, they are returned. If the note was adopted or edited by its owner, `file_proposal` creates a proposal. Otherwise the file is written, `record` stores the hashes, and `Saved` reports waiting notes and sections still behind.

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

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`
- and 3 more

```sh
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The explanation tests check the submit path end to end on fixture wikis: what is refused and why, the base check, the line endings and pictures, the tests section being allowed only where tests reach, and the queue. The plugin, briefing, health and pipeline tests use submit to make explained notes and then check what the rest of the wiki does with them, such as notes behind the code or moved. The exact wording of each issue message is less likely to be pinned.

## Gotchas

- A submit must name the files read beyond the note's sources; a later change to one marks the explanation behind.
- A section sent again without a picture loses its picture; the pictures of sections not sent stay.
- Files named as read that are gone are not recorded, and kept sections are not marked as written from them.
- The agent name is cut to 80 characters with control characters removed.
- The search index is not refreshed here; the caller does it after `Saved`.

## See also

- [[_index]]
- [[cw-wiki]]
