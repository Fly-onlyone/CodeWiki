---
tags: [core, cw-wiki, module]
---

# Sources Module

> What the vault records of the files a note is written from.

## What it does

An explanation is written from certain repository files. The vault records a hash of each. This module answers one question: does a recorded file still read the same? The answer decides whether a note is behind the code. A sync and a submission both ask it, so the queue, the counts and the next sync agree.

## Source

- `crates/cw-wiki/src/generate/sources.rs` — module `cw_wiki::generate::sources`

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
- [[Generate Module]] — from `a_scan_without_a_hash_keeps_the_hash_a_writer_recorded`, `a_source_recorded_without_a_hash_holds_while_the_file_exists`
- [[cw-wiki]] — from `update_behind`
- [[Edit Module]] — from `file_note`
- [[Submit Module]] — from `explained`

## Tested by

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- and 9 more

```sh
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
```

## What the tests protect

The explanation tests check that a note becomes behind when a source changes or vanishes, that a submit against old facts is refused, and that CRLF files and notes with pictures keep working. A pipeline test checks that a second sync of a tested repository writes nothing. A source recorded without a hash holds while the file exists, and a scan without a hash keeps the hash a writer recorded.

Not protected: the path guard in `file_bytes` (colon, absolute and `..` paths) has no direct test I could find.

## Gotchas

- A hash recorded before scans normalised CRLF to LF is of raw bytes. If `hash_holds` did not accept it, every CRLF file would read as changed.
- An empty recorded hash means "too large to hash", so it never marks a note behind while the file exists.
- `changed_sources` rewrites `source.hash` when the old raw-bytes hash still holds. Callers pass sources by mutable slice for that reason.
- The `CHANGED` and `GONE` endings are matched as text elsewhere. Do not change them.

## See also

- [[_index]]
- [[cw-wiki]]
