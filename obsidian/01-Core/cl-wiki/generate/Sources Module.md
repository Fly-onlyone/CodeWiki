---
tags: [core, cl-wiki, module]
---

# Sources Module

> What the vault records of the files a note is written from.

## What it does

An explanation is written from certain repository files. The vault records a hash of each. This module answers one question: does a recorded file still read the same? The answer decides whether a note is behind the code. A sync and a submission both ask it, so the queue, the counts and the next sync agree.

## Source

- `crates/cl-wiki/src/generate/sources.rs` — module `cl_wiki::generate::sources`

## How it works

`file_bytes` reads a repository file, but only if the path stays inside the repository: it refuses empty paths, a colon, a leading slash or backslash, and any `..` part. `file_hash` hashes those bytes the way a scan does.

`changed_sources` walks the sources of one note. It takes the hash from the scan's `known` map, or hashes the file from disk when the scan lacks it. A matching hash is fine. An empty recorded hash (a file too large to read) holds while the file exists. A different hash still holds when `hash_holds` says the raw bytes match what was recorded; the record is then upgraded to the new hash. Otherwise the note gets a line ending in `CHANGED`, or in `GONE` when the file is missing.

`hash_holds` accepts two hash kinds: the scan's `source_hash` and the plain SHA-256 of the raw bytes.

## Items

- `fn file_bytes(root: &Path, path: &str) -> Option<Vec<u8>>` — the bytes of the repository file `path`; nothing for a file that is gone or leaves the repository.
- `changed_sources` — the files an explanation was written from that read otherwise now, as one line of `NoteEntry::behind` each. `known` holds the hashes a scan just made; a file it lacks is hashed from disk. A sync and a submission both decide by this, so that the queue, the counts and the next sync agree.
- `pub(crate) const CHANGED: &str` — how a line of `NoteEntry::behind` ends that names a file that reads otherwise.
- `pub(crate) const GONE: &str` — how a line of `NoteEntry::behind` ends that names a file that is gone.
- `pub(crate) fn file_hash(root: &Path, path: &str) -> Option<String>` — the hash of the repository file `path` as it is now, made as a scan makes it; nothing for a file that is gone or leaves the repository.
- `pub(crate) fn hash_holds(root: &Path, path: &str, hash: &str) -> bool` — whether the repository file `path` is as it was when the vault recorded `hash` for it. A hash recorded before a scan read CRLF as LF is of the file's raw bytes: it holds while those bytes stay the same, or every file with CRLF line endings would read as changed.

## Depends on

- [[Hash Module]] — uses `sha256_hex`, `source_hash`
- [[SourceRef]] — uses `SourceRef`

## Used by

- [[Explanations Module]] — from `brief`, `changed_files`, `changed_since_sync`, `gone_files`
- [[cl-wiki]] — from `update_behind`
- [[Edit Module]] — from `file_note`
- [[Submit Module]] — from `explained`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/git.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- and 10 more

```sh
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test git
```

## What the tests protect

The explanation tests check, end to end, the promises this module makes:

- A note becomes behind when a file it was written from changes, and the line says `changed`. When such a file is deleted, the line says it is gone, and naming it in `read` clears the note.
- A file named in `read` that is outside the repository (`../outside.rs`) or missing is not recorded as a source, while a path with backslashes is read as the same file.
- A submit against old facts is refused until a sync. A sync that changes no fact lets the note be written, because the sync reads the file as it is now.
- A file with CRLF line endings holds up no note. A hash of raw bytes still holds while the bytes are the same, is behind once they change, and a sync renews it to the hash every checkout makes, so a checkout with LF endings agrees.
- A source recorded without a hash is turned back to a sync once its file is gone.

The briefing, decisions and agent-docs tests reach this code by syncing a wiki or submitting a note, and assert nothing about hashes or behind lines. The queue tests list notes and briefs and need no changed file. The git test file `crates/cl-wiki/tests/git.rs` can reach this module through file dependencies, but calls none of its functions: it checks what git says about deleted, moved and changed files, not how a file is hashed.

Unprotected: the path guard in `file_bytes` is tested only for a `..` part and an absent file; a colon or a leading slash or backslash has no test of its own. No test here names a file that cannot be read for a reason other than being absent.

## Gotchas

- A hash recorded before scans normalised CRLF to LF is of raw bytes. If `hash_holds` did not accept it, every CRLF file would read as changed.
- An empty recorded hash means "too large to hash", so it never marks a note behind while the file exists.
- `changed_sources` rewrites `source.hash` when the old raw-bytes hash still holds. Callers pass sources by mutable slice for that reason.
- The `CHANGED` and `GONE` endings are matched as text elsewhere. Do not change them.

## See also

- [[_index]]
- [[cl-wiki]]
