---
tags: [core, cw-core]
---

# Error

> The error every engine crate returns.

## What it does

The one error enum of the engine crates, behind the `Result` alias in [[Error Module]]. Its four cases cover file trouble with a path, invalid data, a missing thing, and a failure from another library.

## Source

- `crates/cw-core/src/error.rs` — definition of `Error`

## How it works

Code builds errors with four constructors. `io` takes the path and the I/O error, so the message says where it failed. `invalid` is for bad input, bad files or refused requests. `not_found` names what is missing. `external` takes the failed operation and any displayable error, and keeps its text.

Messages are formed by `thiserror`: `I/O error at <path>: ...`, `invalid data: ...`, `not found: ...`, and `<context>: <message>`. Server code such as [[Api Module]] wraps the error in its own `ApiError`.

## Items

Declared as `pub enum Error`.

Members:

- `pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self` — an I/O error on `path`.
- `pub fn invalid(message: impl Into<String>) -> Self` — data or an argument that is not valid, with the reason.
- `pub fn not_found(what: impl Into<String>) -> Self` — something asked for that does not exist; `what` names it.
- `pub fn external(context: impl Into<String>, err: impl std::fmt::Display) -> Self` — wrap an error from a third-party library with the operation that failed.

## Used by

- [[Proposal Module]] — from `approve_by`, `check_id`, `close_retire`, `create_as`
- [[cw-embed]] — from `checked`, `finish`, `from_config`, `get_json`
- [[Query Module]] — from `check_vault_path`, `dependency_path`, `find_entry`, `read_note_as`
- [[Repos Module]] — from `add`, `get`, `load`, `remove`
- [[Settings Module (cw-server)]] — from `apply`, `change`, `checked`, `message`
- [[Explanations Module]] — from `approve_keeping_by`, `brief`, `not_explainable`, `note_text`
- [[Coverage Module]] — from `import`, `parse_cobertura`, `parse_lcov`, `save`
- [[Generate Module]] — from `generate_with`, `keep_placed_pictures`, `write_note`, `write_readme`

## Tested by

- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/coverage.rs`

```sh
cargo test -p cw-server --test embed_job
cargo test -p cw-wiki --test coverage
```

## What the tests protect

No test targets this type directly; it is reached from the code that returns it. The coverage test in `crates/cw-wiki/tests/coverage.rs` checks that importing a coverage report from a missing folder or file gives the `NotFound` case, and that text which is not a coverage report gives the `Invalid` case. So callers can rely on those two cases for those inputs. The embed job test in `crates/cw-server/tests/embed_job.rs` uses `Error::invalid` only inside a stand-in embedder that fails like a server that is down; it checks nothing about the type.

Left unprotected: the message text of each case, the path in `Io`, and the `External` wrapper that keeps only the error's text. A change to a message would break no test.

## Gotchas

- `external` keeps only text, not the original error, so it cannot be inspected later.
- Messages reach users and agents as written. Write them as sentences someone can act on.
- `Invalid` carries no path. Put the file name in the message.

## See also

- [[_index]]
- [[Error Module]]
