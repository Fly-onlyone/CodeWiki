---
tags: [core, cl-core, module]
---

# Secret Module

> Secrets kept in a settings file: API keys and the token of a remote backend.

## What it does

Stores secrets, such as API keys and a remote backend's token, in settings files without writing them in plain text. On Windows a secret is encrypted with the Data Protection API for the signed-in user, and the file holds the encrypted bytes as hex text. Another account or computer cannot read it. Other systems have no such store, so there a secret comes from an environment variable only.

## Source

- `crates/cl-core/src/secret.rs` — module `cl_core::secret`

## How it works

`protect` rejects an empty secret, encrypts the rest through the platform submodule, and returns hex. `unprotect` reverses it: it decodes the hex, rejects empty data, decrypts, and requires valid UTF-8. Any failure becomes an error with a plain message. `available` tells callers whether saving can work at all (true only on Windows), so settings screens can say so.

`hint` returns the last 4 characters of a secret so the owner can tell which key is saved. Secrets shorter than 12 characters give an empty hint. [[Remote Module]] and [[Settings]] store the hint next to the encrypted value.

On Windows the call also mixes in a fixed text (`CodeLore settings v1`) so another program run by the same user does not decrypt a CodeLore secret by accident. It is not a key. The user account is the protection.

## Items

- `const HINT_FLOOR: usize` — A secret shorter than this shows no hint: its last characters would be too large a part of it.
- `const HINT_CHARS: usize` — characters of a secret's end that the hint shows.
- `pub fn available() -> bool` — whether this system can save a secret.
- `pub fn protect(plain: &str) -> Result<String>` — encrypt `plain` for the current user and return the text to store.
- `pub fn unprotect(stored: &str) -> Result<String>` — the secret behind text that `protect` returned, when the same user on the same machine asks.
- `pub fn hint(plain: &str) -> String` — the end of a secret, shown so that its owner can tell which one is saved. Empty for a short secret.

Submodules: [[Platform Module]].

## Depends on

- [[Platform Module]] — uses `protect`, `unprotect`
- [[Error Module]] — uses `Result`
- [[Error]] — uses `invalid`

## Used by

- [[Remote Module]] — from `save_in`, `token_in`
- [[Settings Module (cl-server)]] — from `apply`, `describe`
- [[codelore]] — from `a_saved_backend_on_this_machine_is_asked`
- [[Resolved]] — from `saved_secret`
- [[Settings]] — from `set`

## Tested by

5 tests inline in `crates/cl-core/src/secret.rs`.

- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook/worktree_backend.rs`

```sh
cargo test -p cl-core --lib secret::
cargo test -p codelore --test hook
```

## What the tests protect

The unit tests inside `crates/cl-core/src/secret.rs` hold the promises; which run depends on the system.

On Windows:
- A protected secret reads back, is stored as hex, and does not appear in clear or as plain hex of itself. Text beyond ASCII survives.
- Hex that the system did not encrypt, or a stored secret with one byte changed, does not read back.

On other systems, `available` is false and `protect` and `unprotect` fail.

On every system, an empty secret and an empty or non-hex stored text are refused. The hint is the last four characters of a long secret, counted in characters not bytes, and empty for a secret shorter than twelve characters.

One test of the hook suite, in `crates/codelore/tests/hook/worktree_backend.rs`, uses `protect` on Windows to write a saved backend token into `remote.json`, then checks that the hook reads it back and asks that backend on this machine. It shows the token round trip works for a caller outside the module. It is not compiled on other systems.

The server tests in `crates/cl-server/tests/api/settings.rs` save an API key through the settings endpoint and check that it never appears in an answer or in the file in clear.

Left unprotected: the fixed mix-in text of the Windows call, decryption by another user or machine (not testable in one run), and the freeing of the system buffer.

## Gotchas

- A stored secret cannot be moved. Copy the settings file to another user or machine and `unprotect` fails; the user must enter the secret again.
- The fixed text mixed into the Windows call is part of the stored form. No test pins it, so changing it would make every secret saved so far fail to read, and nothing would say so until a user's key stopped working.
- On non-Windows systems `protect` cannot save. Use environment variables.
- Never log a plain secret. Only the hint is meant to be shown.
- The Windows code uses `unsafe` calls and frees the system buffer with `LocalFree` after copying.

## See also

- [[_index]]
- [[cl-core]]
