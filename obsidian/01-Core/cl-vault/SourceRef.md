---
tags: [core, cl-vault]
---

# SourceRef

> A source file a note describes, with the content hash seen at generation.

## What it does

Links a note to one source file it describes, with the hash of that file when the note was generated or explained. Comparing the stored hash with the file's current hash is how CodeLore learns that a note may be out of date.

## Source

- `crates/cl-vault/src/manifest.rs` — definition of `SourceRef`

## How it works

A [[NoteEntry]] holds a list of these, one for each file it cites. Each has the repository path, an optional list of symbol names, and the hash. The `Explained` record in [[Manifest Module]] holds the same kind of list for the files an agent read when it wrote an explanation: the note's sources plus the files the agent says it read. A changed hash on any of them marks the explanation as possibly behind the code. `VaultMeta::notes_for_source` finds the notes that cite a path by comparing `SourceRef::path`.

## Items

Declared as `pub struct SourceRef`.

## Used by

- [[Generate Module]] — from `NoteInput`, `a_scan_without_a_hash_keeps_the_hash_a_writer_recorded`, `a_source_recorded_without_a_hash_holds_while_the_file_exists`
- [[cl-wiki]] — from `input_of`
- [[Manifest Module]] — from `Explained`
- [[Own Project Tests Module]] — from `note`
- [[Submit Module]] — from `explained`
- [[Adopt Module]] — from `cited_sources`
- [[Sources Module]] — from `changed_sources`
- [[NoteEntry]] — from `NoteEntry`

## Tested by

11 tests inline in `crates/cl-vault/src/manifest.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/proposals.rs`, `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`
- and 8 more

```sh
cargo test -p cl-vault --lib manifest::
cargo test -p cl-server --test api
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

`SourceRef` is plain data. The inline tests of [[Manifest Module]] save and load entries that hold sources, and check that a lookup by source path finds the note that cites it, so the path and the hash survive a save. The metadata folder tests (`.codelore`, or `.codewiki` in an old vault) save the same entries in either place.

The real checks are in [[Tests of cl-wiki (pipeline.rs)]] and [[Tests of cl-wiki]]. They change a cited file, or a test file the note lists, and check that the explanation is marked behind, and that a file the note stops listing no longer does that. They also check that a submit records the files the agent says it read, and that a checkout with CRLF line endings does not hold a note up: what the agent read is hashed as a scan hashes it. A hash an older version took from raw bytes counts as unchanged while the bytes are the same, and a sync renews it. One submit test makes the manifest save fail and checks that the note and its recorded sources are put back. The API suite reaches the type only through notes it saves and reads.

Unprotected: that an empty symbol list is left out of the saved JSON, and the hash of a file that cannot be read.

## Gotchas

- The symbol list is left out of the saved JSON when empty.
- The hash is the one seen when the note was generated or explained. It changes only when the note is written again, with one exception: a sync renews a hash that an older version took from raw bytes, so that checkouts with other line endings agree.
- A file the agent read that is not a cited source of the note is still tracked, through the `Explained` list.

## See also

- [[_index]]
- [[Manifest Module]]
