---
tags: [core, cl-core, module]
---

# Hash Module

> Content hashing used for change detection.

## What it does

Small hashing helpers. CodeLore hashes file and note content to tell whether anything changed, so regeneration is skipped when nothing did. The same module signs and checks webhook data.

## Source

- `crates/cl-core/src/hash.rs` — module `cl_core::hash`

## How it works

`sha256_hex` returns the lowercase hex SHA-256 of bytes. It is the basis of change detection, repository ids and input hashes.

`source_hash` hashes a source file for change detection. It reads every CRLF as LF first, so a file checked out with either line ending gives the same hash. A lone CR and every other byte stay as they are. [[Scan Module]] uses it for source files.

`normalize_text` prepares text before hashing: it drops a leading byte-order mark, trims trailing spaces on each line, ends every line with a single newline, and removes extra blank lines at the end. So Windows and Unix line endings, editor whitespace, and git autocrlf do not look like edits. [[Manifest Module]] uses it for note bodies.

`hmac_sha256` builds HMAC-SHA256 by hand (RFC 2104). A key longer than the 64-byte block is hashed first, a shorter one is padded with zeros. Tests check it against RFC 4231 and GitHub's webhook example. [[Api Module]] uses it to verify webhook signatures.

`constant_time_eq` compares two byte strings without stopping at the first difference.

## Items

- `pub fn sha256_hex(bytes: impl AsRef<[u8]>) -> String` — lowercase hex SHA-256 of `bytes`.
- `pub fn source_hash(bytes: &[u8]) -> String` — the hash of a source file, for change detection: the SHA-256 of its bytes with every CRLF read as LF. Git hands out the same file with either line ending (`core.autocrlf`, an `eol` attribute, an editor that saved it), and a wiki is committed and then read on other machines and checkouts. A hash of the raw bytes called such a file changed there: its notes were marked behind, and a check that the wiki is in sync failed for line endings alone. A lone CR stays, and so does every other byte.
- `const BLOCK: usize` — SHA-256 block size in bytes.
- `pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32]` — HMAC-SHA256 of `message` under `key` (RFC 2104), used to verify webhook signatures.
- `pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool` — compare without leaking how many leading bytes matched.
- `pub fn normalize_text(text: &str) -> String` — normalize text before hashing so that line-ending and trailing-whitespace differences (git autocrlf, editor settings) are not reported as edits.

## Used by

- [[cl-wiki]] — from `a_sync_renews_a_raw_byte_hash_so_another_checkout_agrees`, `an_explanation_recorded_from_raw_bytes_is_behind_only_when_they_change`, `input_of`
- [[cl-server]] — from `a_note_written_while_the_job_embeds_gets_the_vector_of_its_new_text`, `signature`
- [[codelore]] — from `hand_made`, `the_other_notes_that_cite_the_file_are_named_and_the_smallest_note_speaks`
- [[Proposal Module]] — from `create_agent`, `create_retire`
- [[Own Project Tests Module]] — from `a_file_that_changed_since_its_note_was_written_is_stale`, `the_wiki_of_a_project_answers_for_a_file_from_the_vault_alone`
- [[Sources Module]] — from `file_hash`, `hash_holds`
- [[Hook Briefed Module]] — from `file`
- [[Paths Module]] — from `repo_id`

## Tested by

6 tests inline in `crates/cl-core/src/hash.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/webhook.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`
- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook.rs`, `crates/codelore/tests/hook/cards.rs`

```sh
cargo test -p cl-core --lib hash::
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
cargo test -p cl-wiki --test explanations
cargo test -p codelore --test hook
```

## What the tests protect

Unit tests inside `crates/cl-core/src/hash.rs` hold the hash functions themselves in place:

- A hash is stable for the same input.
- A source file hashes the same with Unix or Windows line endings; a lone CR, a blank line more and other bytes still count as changes.
- `hmac_sha256` matches the RFC 4231 vectors, long keys included, and GitHub's webhook example, so a signature GitHub sends will verify.
- `constant_time_eq` tells equal from different content and length.
- `normalize_text` ignores line endings, a byte-order mark, trailing space and extra blank lines at the end.

Integration suites guard the uses. `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs` checks that files with CRLF endings hold up no note, that an explanation recorded from raw bytes is behind only when the bytes change, and that a sync renews a raw-byte hash to the `source_hash` of the file, so another checkout with other line endings agrees. `crates/cl-server/tests/api/webhook.rs` signs webhook bodies with `hmac_sha256` and checks that the webhook is off without a secret, rejects a wrong or unprefixed signature, and rejects a body changed by one byte. `crates/cl-server/tests/embed_job.rs` uses `sha256_hex` to check that each stored vector of a note was made from the note's newest text.

The hook tests in `crates/codelore/tests/hook.rs` and `crates/codelore/tests/hook/cards.rs` call `source_hash` only to build their hand-made project: a note's recorded source hash, and a crate note that cites a file. They check what the hook prints, not the hash.

Left unprotected: the timing of `constant_time_eq` is not measured, and `normalize_text` is not checked for a lone CR.

## Gotchas

- Hash source files with `source_hash` and note text with `normalize_text` before comparing across machines. A hash of raw bytes differs for CRLF files, and the wiki would then mark notes behind for line endings alone.
- `normalize_text` removes a trailing blank line, so a note with and without a final empty line hashes the same.
- Use `constant_time_eq` for tokens and signatures, never `==`; the early exit of `==` leaks how many leading bytes matched.
- Different lengths compare unequal at once. The length itself is not hidden.
- Wikis recorded before CRLF was read as LF hold hashes of raw bytes. A sync renews them to the `source_hash` of the file, so keep `source_hash` stable: changing it marks every explanation behind.

## See also

- [[_index]]
- [[cl-core]]
