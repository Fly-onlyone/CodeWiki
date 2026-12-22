---
tags: [core, cl-client, module]
---

# Remote Module

> A backend on another machine, or in Docker, that the user chose in the app instead of naming it with `CODELORE_URL`.

## What it does

Lets a user point the app at a backend in Docker or on another machine, without setting environment variables. The address, a use flag and an encrypted token are saved in `remote.json` in the data directory. Only clients write that file. The backend keeps its settings in another file, so neither side overwrites the other. Tokens are encrypted for the current user through [[Secret Module]].

## Source

- `crates/cl-client/src/remote.rs` — module `cl_client::remote`

## How it works

`save_in` checks the address with `normalized` (must start with http:// or https://, trailing slash removed). With a new token, it encrypts it with `protect` and stores a short `hint` (the last characters) beside it. With `None`, it reuses the saved token, but only when the saved address is the same. Then it writes `{url, use: true, token}`.

`write` saves to `remote.json.tmp` and renames it over the old file, so a reader never sees half a file.

`saved_in` returns the address, the use flag and the hint, never the token. `token_in` decrypts it on demand. `set_in_use_in` flips the `use` flag, keeping address and token, so a user can go back to the local backend and return later. `forget_in` deletes the file and treats a missing file as success.

[[Backend]] calls `saved_in` and `token_in` when it chooses a backend.

## Items

- `pub(crate) const FILE: &str` — the file's name in the data directory.
- `pub struct Remote` — the saved backend, without its token.
- `fn file(data_dir: &Path) -> PathBuf` — private function, returns `PathBuf`; called by `forget_in`, `read`, `write`.
- `fn read(data_dir: &Path) -> Option<Value>` — private function, returns `Option<Value>`; called by `save_in`, `saved_in`, `set_in_use_in`, `token_in`.
- `fn write(data_dir: &Path, value: &Value) -> Result<(), String>` — the new file replaces the old one in one step, so a reader never sees half of it.
- `pub(crate) fn saved_in(data_dir: &Path) -> Option<Remote>` — the saved backend, when there is one.
- `pub(crate) fn token_in(data_dir: &Path) -> Result<String, String>` — the saved backend's token.
- `pub(crate) fn normalized(url: &str) -> Result<String, String>` — an address as it is saved and called: with its scheme, without a slash at the end.
- `pub(crate) fn save_in(data_dir: &Path, url: &str, token: Option<&str>) -> Result<(), String>` — save a backend and make clients use it. `token: None` keeps the token saved for the same address.
- `pub(crate) fn set_in_use_in(data_dir: &Path, in_use: bool) -> Result<(), String>` — make clients use the saved backend, or the one on this machine. Nothing saved is the same as not using it.
- `pub(crate) fn forget_in(data_dir: &Path) -> Result<(), String>` — forget the saved backend and its token.

## Depends on

- [[Secret Module]] — uses `hint`, `protect`, `unprotect`

## Used by

- [[cl-client]] — from `a_saved_backend_is_used_and_never_replaced_by_a_local_one`, `check_remote_in`, `forget_remote`, `save_remote`
- [[Settings Pages Module]] — from `Fixture`, `Model`, `the_backend_page_names_the_backend_and_offers_another`
- [[Backend]] — from `named`

## Tested by

3 tests inline in `crates/cl-client/src/remote.rs`.

- [[Tests of cl-client]] — `crates/cl-client/tests/log_secrets.rs`

```sh
cargo test -p cl-client --lib remote::
cargo test -p cl-client --test log_secrets
```

## What the tests protect

The inline tests in the module work on a temporary data folder. They hold these promises:

- An address needs its scheme and loses its last slash.
- With nothing saved, the answer is the backend on this machine. Going back to it needs no file, choosing a saved backend that does not exist fails, forgetting nothing succeeds, and a first save needs a real token.
- A saved backend keeps its token encrypted: the file does not hold the token and no half-written draft file stays behind. The address, the use flag and the hint read back without the token. Going back to the local backend keeps address and token. The same address saves again without a token, and another address without a token is refused.

The last of these tests is compiled on Windows only, since it needs the system's encryption. Elsewhere only the first two run.

The `log_secrets` test lives beside them but guards another promise, that a request leaves no token in the log. It reaches this module only because it connects through a backend named by the environment.

What they leave unprotected: the message for a token that another Windows user cannot read, the failure of encryption itself, and a broken `remote.json` reading as nothing saved. The atomic rename in `write` is not tested as such, so a half-written file after a crash would not be noticed.

## Gotchas

- A token belongs to one address. Saving a different address without a token fails with "enter the token of the backend"; a token is never sent to another backend.
- A token is encrypted for one Windows user on one machine. Another user or machine gets "the saved token cannot be read ... enter it again". Where encryption is unavailable, saving fails and the message suggests `CODELORE_URL` and `CODELORE_TOKEN`.
- `CODELORE_URL` (or the legacy `CODEWIKI_URL`) wins over this file.
- `set_in_use_in(false)` with nothing saved succeeds, because nothing saved already means local. `set_in_use_in(true)` with nothing saved fails.
- A missing or broken `remote.json` reads as nothing saved, not as an error.

## See also

- [[_index]]
- [[cl-client]]
