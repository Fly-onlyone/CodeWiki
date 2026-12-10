---
tags: [core, cw-wiki, module]
---

# Sources Module

> What the vault records of the files a note is written from.

## Source

- `crates/cw-wiki/src/generate/sources.rs` — module `cw_wiki::generate::sources`

## How it works

1. `Run::update_behind` in [[cw-wiki]] and `record` in [[Explanations Module]] call `changed_sources`. `changed_sources` calls `file_hash`, then `hash_holds`.
2. `changed_since_sync` in [[Explanations Module]] and `Review::explained` in [[Submit Module]] call `file_hash`. `file_hash` calls `file_bytes`, then `source_hash` in [[Hash Module]].
3. `OwnWiki::file_note` in [[Briefing Module]] and `brief` in [[Explanations Module]], and 1 more, call `hash_holds`. `hash_holds` calls `file_bytes`, then `source_hash`, then `sha256_hex` (both in [[Hash Module]]).

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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
- [[Briefing Module]] — from `file_note`
- [[Submit Module]] — from `explained`

## Tested by

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[cw-wiki]]
