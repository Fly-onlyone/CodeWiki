---
tags: [core, cl-core, module]
---

# Error Module

> One error type shared by the engine crates.

## What it does

Gives the engine crates one error type, [[Error]], and one `Result<T>` alias. Index, vault, wiki and embed code all return it, so errors pass between crates with `?` and no conversion code.

## Source

- `crates/cl-core/src/error.rs` — module `cl_core::error`

## How it works

[[Error]] has five cases: `Io` (file trouble, with the path), `Invalid`, `NotFound`, `Busy` (too much is going on to run the call now; nothing was done, so it can be made again) and `External` (a failure from another library). Four have a constructor (`io`, `invalid`, `not_found`, `external`), so callers write `Error::invalid("...")` instead of building the variant. `Busy` has none. `external` takes the operation's name and the library error, and keeps only the error's text. The message shown is built by `thiserror`.

`user_message` gives the text a person reads: an `Invalid` or `Busy` error without its prefix, every other case as displayed.

## Items

- `pub type Result<T> = std::result::Result<T, Error>` — `Result` with this crate's `Error` as the error type.
- [[Error]] — the error every engine crate returns.

## Depends on

- [[Error]] — uses `Error`

## Used by

- [[Proposal Module]] — from `approve`, `approve_by`, `check_id`, `close_retire`
- [[Index]] — from `collect`, `crates`, `edges`, `edges_from`
- [[cl-index]] — from `document_opening`, `documents`, `matches`, `nearest`
- [[Query Module]] — from `answer`, `check_vault_path`, `context`, `dependency_path`
- [[Explanations Module]] — from `approve`, `approve_keeping`, `approve_keeping_by`, `brief`
- [[Sync Module]] — from `apply_renames`, `carry`, `choose_leaving`, `describe_packages`
- [[Semantic Module]] — from `behind`, `built`, `embed_documents`, `embed_documents_with`
- [[Service Module]] — from `built`, `index_note`, `index_notes`, `is_stale`

## Tested by

1 test inline in `crates/cl-core/src/error.rs`.

- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/coverage.rs`

```sh
cargo test -p cl-core --lib error::
cargo test -p cl-server --test embed_job
cargo test -p cl-wiki --test coverage
```

## What the tests protect

One test inside `crates/cl-core/src/error.rs` holds `user_message`: an `Invalid` error reads without its prefix for a person, `to_string` keeps the prefix for logs, and `NotFound` keeps its own.

The coverage test in `crates/cl-wiki/tests/coverage.rs` checks that importing a coverage report from a missing folder or file gives the `NotFound` case, and that text which is not a coverage report gives the `Invalid` case. The embed job test in `crates/cl-server/tests/embed_job.rs` uses `Error::invalid` only inside a stand-in embedder that fails like a server that is down, and checks that the job reports its text. Tests in the backend check that its gate returns `Busy` and that the route answers it with status 429 and no prefix.

Left unprotected: the message text of `Io` and `External`, the `Io` path, the `External` wrapper that keeps only the error's text, and the `Result` alias.

## Gotchas

- `external` stores a string, so the original error type and its source chain are lost. Match on it before wrapping if you need it.
- Only `Io` carries a path. Add the path to `Invalid` messages yourself.
- `Io` is the only case that keeps its source error; `External` has just a context and a message.
- `user_message` differs from `to_string` only for `Invalid` and `Busy`. Show people the first, log the second.
- Return `Busy` only when nothing was changed: a caller takes it as safe to repeat.

## See also

- [[_index]]
- [[cl-core]]
