---
tags: [core, cl-core]
---

# Error

> The error every engine crate returns.

## What it does

The one error enum of the engine crates, behind the `Result` alias in [[Error Module]]. Its five cases cover file trouble with a path, invalid data, a missing thing, a backend too busy to run a request, and a failure from another library.

## Source

- `crates/cl-core/src/error.rs` — definition of `Error`

## How it works

Code builds most errors with four constructors. `io` takes the path and the I/O error, so the message says where it failed. `invalid` is for bad input, bad files or refused requests. `not_found` names what is missing. `external` takes the failed operation and any displayable error, and keeps its text. `Busy` has no constructor: the backend's gate builds it when a call cannot run in time. Nothing was done, so the same request can be made again.

Messages are formed by `thiserror`: `I/O error at <path>: ...`, `invalid data: ...`, `not found: ...`, `busy: ...`, and `<context>: <message>`. Logs keep this whole display.

Where a person reads the error (a banner, an answer of the API, the last line of a command), code calls `user_message`. For `Invalid` and `Busy` it returns the text alone, because the reason already says what is wrong and the prefix only tells kinds apart. Every other case reads as it displays. The server wraps the error in its own `ApiError` (see [[Api Module]]), which answers 404 for `NotFound`, 400 for `Invalid`, 429 for `Busy` and 500 for the rest.

## Items

Declared as `pub enum Error`.

Members:

- `pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self` — an I/O error on `path`.
- `pub fn invalid(message: impl Into<String>) -> Self` — data or an argument that is not valid, with the reason.
- `pub fn not_found(what: impl Into<String>) -> Self` — something asked for that does not exist; `what` names it.
- `pub fn external(context: impl Into<String>, err: impl std::fmt::Display) -> Self` — wrap an error from a third-party library with the operation that failed.
- `pub fn user_message(&self) -> String` — the error in the words a person reads: a banner, an answer of the API, the last line of a command. An `Error::Invalid` and an `Error::Busy` say why in their own words, and the prefix that tells kinds of error apart adds nothing there; every other error reads as it displays. A log keeps the whole display.

## Used by

- [[Proposal Module]] — from `approve_by`, `check_id`, `close_retire`, `create_as`
- [[cl-embed]] — from `checked`, `finish`, `from_config`, `get_json`
- [[Settings Module (cl-server)]] — from `apply`, `change`, `checked`, `listing_problem`
- [[Query Module]] — from `check_vault_path`, `dependency_path`, `find_entry`, `read_note_as`
- [[Repos Module]] — from `folder`, `get`, `load`, `remove`
- [[Explanations Module]] — from `approve_keeping_by`, `brief`, `not_explainable`, `note_text`
- [[Coverage Module]] — from `import`, `parse_cobertura`, `parse_lcov`, `save`
- [[Generate Module]] — from `generate_with`, `keep_placed_pictures`, `write_note`, `write_readme`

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

One test inside `crates/cl-core/src/error.rs` holds `user_message` to its promise: an `Invalid` error reads without its prefix for a person, while `to_string` still starts with "invalid data: ", and a `NotFound` error keeps its "not found: " prefix.

The tests of the backend's gate check that it returns `Busy`, and a test beside the routes checks that the answer is status 429 with a message that has no prefix and says nothing was changed. The coverage test in `crates/cl-wiki/tests/coverage.rs` checks that a missing report gives `NotFound` and that text which is no coverage report gives `Invalid`. The embed job test only uses `invalid` inside a stand-in embedder that fails, and checks that the job reports the text.

Left unprotected: the message text of `Io` and `External`, the path in `Io`, and that `External` keeps only the error's text.

## Gotchas

- `external` keeps only text, not the original error, so it cannot be inspected later.
- Messages reach users and agents as written. Write them as sentences someone can act on.
- `Invalid` carries no path. Put the file name in the message.
- Use `user_message` for text a person reads and `to_string` for logs. They differ for `Invalid` and `Busy`.
- Return `Busy` only when nothing was changed. A caller takes it as safe to repeat.

## See also

- [[_index]]
- [[Error Module]]
