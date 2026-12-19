---
tags: [core, cw-core]
---

# Resolved

> The settings in effect: for each one, the environment variable when it is set, otherwise the saved value, otherwise the default.

## What it does

The answer to "what value does this setting have right now?" For each of the 12 settings it holds the value in effect and where it came from: the environment, the saved file, or the default. Code that needs a setting, such as the embedder or a server address, reads it here, not from the file or the environment directly. The [[Settings Module (cw-core)]] note lists the settings.

## Source

- `crates/cw-core/src/settings.rs` — definition of `Resolved`

## How it works

`from_parts` goes through every [[Key]]. A set, non-blank environment variable wins (`Source::Env`). The variable is read under its `CODELORE_` name first and, if that is blank, under its legacy `CODEWIKI_` name, so a setup made before the rename still works and the new name wins when both are set. Otherwise a saved value from [[Settings]] is used (`Source::Saved`). Otherwise the key's default is used, which may be none (`Source::Default`).

Secrets are handled apart. If the variable is not set, `saved_secret` decrypts the stored value with [[Secret Module]]. The `SecretState` records unset, from the environment, saved with a hint, or saved but unreadable.

`load` reads the file in the data directory and the real environment. `from_env` ignores the file. `get` looks a value up by environment variable name. `source` and `secret_state` tell a settings page what to show. `from_parts` takes the environment as a function, so tests pass their own.

## Items

Declared as `pub struct Resolved`.

Members:

- `pub fn load(data_dir: &Path) -> Self` — the settings in effect for this process: its environment over the file in `data_dir`.
- `pub fn from_env() -> Self` — the environment alone, as before there was a settings file.
- `pub fn from_parts(saved: &Settings, env: impl Fn(&str) -> Option<String>) -> Self` — resolve `saved` under the environment `env` reads. A variable that is blank counts as not set; a `CODELORE_` variable is also read under its legacy `CODEWIKI_` name (`crate::env::named_with`).
- `fn saved_secret(saved: &Settings, key: Key) -> Entry` — private method, returns `Entry`; called by `Resolved::from_parts`.
- `pub fn get(&self, env: &str) -> Option<String>` — the value in effect for the setting an environment variable names. `None` for a name that is not a setting, and for a setting with neither a value nor a default.
- `pub fn source(&self, key: Key) -> Source` — where the value of `key` comes from.
- `pub fn secret_state(&self, key: Key) -> SecretState` — what is known about the secret `key`.

## Depends on

- [[Settings Module (cw-core)]] — uses `ALL`, `Entry`, `SecretState`, `Source`
- [[Settings]] — uses `Settings`, `secret`, `value`
- [[Env Module]] — uses `named_with`
- [[Secret Module]] — uses `unprotect`
- [[Key]] — uses `Key`

## Used by

- [[Paths Module]] — from `data_dir`, `migrated`, `moving`, `roaming_dir`
- [[Settings Module (cw-server)]] — from `change`, `describe`, `listing_problem`, `resolved`
- [[cw-embed]] — from `from_settings`, `list_models_in`
- [[cw-server]] — from `no_model_server`
- [[cw-wiki]] — from `no_model_server`
- [[Commands Module (codewiki)]] — from `run`
- [[Serve Module]] — from `run`
- [[Logs Module]] — from `get`

## Tested by

16 tests inline in `crates/cw-core/src/settings.rs`.

- [[Tests of codelore-mcp]] — `crates/codelore-mcp/tests/stdin_eof.rs`
- [[Tests of codelore]] — `crates/codelore/tests/agents.rs`, `crates/codelore/tests/folder_roots.rs`
- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook.rs`, `crates/codelore/tests/hook/cards.rs`, `crates/codelore/tests/hook/other_project.rs`, `crates/codelore/tests/hook/turn_end.rs`, `crates/codelore/tests/hook/worktree_backend.rs`
- and 45 more

```sh
cargo test -p cw-core --lib settings::
cargo test -p codelore-mcp --test stdin_eof
cargo test -p codelore --test agents
cargo test -p codelore --test folder_roots
cargo test -p codelore --test hook
```

## What the tests protect

The tests inside `crates/cw-core/src/settings.rs` hold the order of lookup and the secret rules in place:

- The variable wins, then the saved file, then the default. A blank variable counts as not set. With nothing saved and nothing set, the defaults apply, and a setting the old writer once had is no setting.
- A legacy `CODEWIKI_` variable still sets its setting, the new name wins when both are set, and a blank new name lets the legacy one through.
- A secret from the environment is used and not described.
- On Windows, a saved secret is encrypted in the file and read back, and the variable still wins over it.
- A secret that cannot be decrypted gives no value and the state `unreadable` with its hint.

The server tests in `crates/cw-server/tests/api/settings.rs` reach `Resolved` through the settings endpoint. A fresh server reports the defaults with source `default` and writes no file. A saved provider or model shows as `saved`, a blank or null one falls back to the default, and a value set by the environment shows as `env` and cannot be changed through the endpoint. A value set under the legacy name counts as set by the environment and the page names that legacy variable. An environment that still names the removed built-in embedder gives a problem text saying it was removed, and each local server has its default address. On Windows an API key is never echoed back, only its hint.

The hook and command line suites in the `codelore` crate and the stdin test of `codelore-mcp` start the binary with their own `CODELORE_DATA_DIR`, so no test reads the developer's real settings. They check their own behaviour, not these settings.

Left unprotected: the `unreadable` state on systems other than Windows, since the saved-secret tests run on Windows only.

## Gotchas

- It holds decrypted secrets. It has no `Debug` on purpose, so it cannot be printed by accident. Keep it only as long as needed.
- A blank variable counts as not set. A variable of spaces does not hide the saved value.
- A secret that cannot be decrypted gives no value, but the state is `Unreadable`, not `Unset`. A page can then ask the user to enter it again.
- The embedder model has no default of its own, since it depends on the provider.

## See also

- [[_index]]
- [[Settings Module (cw-core)]]
