---
tags: [core, cw-core, module]
---

# Platform Module

> Module `cw_core::secret::platform` defining 7 items, including `unprotect`, `protect`, and `blob`.

## What it does

This private module does the real encryption for [[Secret Module]]. Two versions exist, chosen at compile time. On Windows it calls the Data Protection API (`CryptProtectData` and `CryptUnprotectData`), which ties a secret to the signed-in user on that machine. On other systems it only returns an error, because no store exists there.

## Source

- `crates/cw-core/src/secret.rs` — module `cw_core::secret::platform`

## How it works

`protect` wraps the input and a fixed `ENTROPY` value in system blobs with `blob`, calls the system, and passes the result to `take`. `take` copies the returned bytes into a `Vec` and frees the system memory with `LocalFree`. `unprotect` does the same in reverse. If the system call returns 0, `failed` builds an error from the last OS error. On other systems both functions return the error from `unavailable`, which tells the user to set the environment variable instead.

The flags forbid any window, so a call never blocks on a dialog.

## Items

- `const ENTROPY: &[u8]` — mixed into the encryption, so that another program's call with the same user does not decrypt a CodeWiki secret by accident. It is not a key: the user's account is what protects the secret.
- `fn blob(bytes: &[u8]) -> Result<CRYPT_INTEGER_BLOB>` — private function, returns `Result<CRYPT_INTEGER_BLOB>`; called by `protect`, `unprotect`.
- `fn failed(operation: &str) -> Error` — private function, returns `Error`; called by `protect`, `unprotect`.
- `fn take(output: CRYPT_INTEGER_BLOB) -> Vec<u8>` — copy what the system returned, then give its memory back.
- `pub fn protect(plain: &[u8]) -> Result<Vec<u8>>` — public function, returns `Result<Vec<u8>>`; called by `protect`.
- `pub fn unprotect(stored: &[u8]) -> Result<Vec<u8>>` — public function, returns `Result<Vec<u8>>`; called by `unprotect`.
- `fn unavailable() -> Error` — private function, returns `Error`; called by `protect`, `unprotect`.

## Depends on

- [[Error]] — uses `Error`, `external`, `invalid`
- [[Error Module]] — uses `Result`

## Used by

- [[Secret Module]] — from `protect`, `unprotect`

## Tested by

5 tests inline in `crates/cw-core/src/secret.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/agents.rs`, `crates/codewiki/tests/hook.rs`, `crates/codewiki/tests/proposals_cli.rs`, `crates/codewiki/tests/tests_command.rs`
- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`
- and 12 more

```sh
cargo test -p cw-core --lib secret::
cargo test -p codewiki --test agents
cargo test -p codewiki --test hook
cargo test -p codewiki --test proposals_cli
cargo test -p codewiki --test tests_command
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
```

## What the tests protect

The tests that reach this module are the unit tests in `crates/cw-core/src/secret.rs`, which call it through `protect` and `unprotect` of the [[Secret Module]]. On Windows they check that a secret goes through the system call and reads back, that the stored hex does not hold the secret in clear, that text beyond ASCII survives, and that hex the system did not encrypt, or a stored secret with one byte changed, does not read back. On other systems they check that both calls fail.

The server tests in `crates/cw-server/tests/api.rs` save an API key through the settings endpoint and check that no answer and no file shows it in clear. That reaches this module only on Windows and does not test the encryption itself. The other suites that list this note (`crates/codewiki/tests/hook.rs` and others) reach it only by saving or loading settings.

Left unprotected: the fixed `ENTROPY` value (changing it would break old secrets and no test notices), the refusal of input over 4 GiB, the freeing of the system buffer, and decryption by another user or machine.

## Gotchas

- `ENTROPY` is not a key. The user's account protects the secret; the entropy only stops another program of the same user from decrypting it by accident. Changing the value makes every stored secret unreadable.
- A secret saved by another user or on another machine fails in `unprotect` with a clear message.
- `blob` casts a read-only pointer to mutable because the API wants it; the calls only read it. Inputs over 4 GiB are refused.
- The Windows code is `unsafe`; each block has a SAFETY comment that must stay true if the code changes.

## See also

- [[_index]]
- [[cw-core]]
