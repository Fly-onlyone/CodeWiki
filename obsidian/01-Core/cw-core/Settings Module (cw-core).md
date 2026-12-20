---
tags: [core, cw-core, module]
---

# Settings Module (cw-core)

> Settings the backend keeps for its user: which embedder serves semantic search, and the keys and addresses it needs.

## What it does

Defines the user's settings for the backend and how they are stored. The settings choose which embedder serves semantic search and hold the addresses and API keys of the embedding servers (OpenAI, Ollama, LM Studio, llama.cpp, Lemonade, mistral.rs). They live in `settings.json` in the data directory. Only the backend writes that file. Each setting also has an environment variable that overrides the file, so a Docker or CI setup behaves the same whatever is saved.

## Source

- `crates/cw-core/src/settings.rs` — module `cw_core::settings`

## How it works

Each setting is a [[Key]] constant: its variable name, its place (`section.field`) in the file, whether it is a secret, and its default. `ALL` lists the 12 in page order. `key` finds one by variable name, `key_at` by section and field. `key` also accepts the legacy `CODEWIKI_` spelling of a `CODELORE_` variable.

`load` reads the file into [[Settings]], and gives an empty one when the file is missing or damaged, so a bad file never stops the backend. `update` is the only writer: it reads, runs a change function, removes retired sections, stamps the version and writes through a temporary file and a rename. If the change fails, nothing is written. If the existing file cannot be parsed, it is first moved to `settings.broken.json`.

[[Resolved]] combines the environment, the file and the defaults. It reads each variable under its `CODELORE_` name and then under its legacy `CODEWIKI_` name.

Two cleanups run at server start. `drop_retired` removes the old `llm`, `anthropic` and `cliproxy` sections, which hold encrypted keys that no program uses. `retire_builtin` moves a user of the removed built-in embedder to `local`, clears the model name and the device entry, and deletes the downloaded built-in models. `retired_in_use` names the retired environment variables that are still set, under either prefix, so the program can say so in its log.

## Items

- `pub const FILE: &str` — the file's name in the data directory.
- [[Key]] — one setting: the environment variable that names it everywhere, and where it sits in the file.
- `pub const EMBED_PROVIDER: Key` — public constant; used by `ALL`, `EMBEDDER_KEYS`, `EMBED_ENV`, `change` and 2 more.
- `pub const EMBED_MODEL: Key` — public constant; used by `ALL`, `EMBEDDER_KEYS`, `EMBED_MODEL_ENV`, `change`.
- `pub const LMSTUDIO_URL: Key` — public constant; used by `ADDRESS_KEYS`, `ALL`, `EMBEDDER_KEYS`, `Server::url_env` and 1 more.
- `pub const LLAMACPP_URL: Key` — public constant; used by `ADDRESS_KEYS`, `ALL`, `EMBEDDER_KEYS`, `Server::url_env` and 1 more.
- `pub const LEMONADE_URL: Key` — public constant; used by `ADDRESS_KEYS`, `ALL`, `EMBEDDER_KEYS`, `Server::url_env` and 1 more.
- `pub const ALL: [Key; 12]` — every setting, in the order a page shows them.
- `pub fn retired_in_use(env: impl Fn(&str) -> Option<String>) -> Vec<String>` — the retired variables of `RETIRED_VARIABLES` that `env` has set, by the name they are set under: a `CODELORE_` one is retired under its legacy `CODEWIKI_` name too. A blank value counts as unset.
- `pub fn key(env: &str) -> Option<Key>` — the setting an environment variable names, by its name or, for a `CODELORE_` variable, by its legacy `CODEWIKI_` name.
- `pub fn key_at(section: &str, field: &str) -> Option<Key>` — the setting at `section.field`.
- [[Settings]] — what `settings.json` holds.
- `pub fn load(data_dir: &Path) -> Settings` — the saved settings. A missing or unreadable file gives none, so a damaged file never stops the backend.
- `update` — read the file, apply `change` and write it back. The new file replaces the old one in one step, so a reader never sees half of it. When `change` fails, nothing is written.
- `pub fn drop_retired(data_dir: &Path) -> Result<bool>` — take the settings in `RETIRED_SECTIONS` out of the file. Returns whether it held any. A file without them is not written, and neither is one that is missing or cannot be read.
- `pub fn retire_builtin(data_dir: &Path) -> Result<Retired>` — move a user of the removed built-in embedder to a working state. A saved `builtin` choice becomes `local` and its model name is cleared, since the name belonged to the built-in engine. `embed.device` leaves the file, and the built-in models in `<data_dir>/models` are deleted (`delete_models`). A file that holds none of these is not written.
- `pub enum Source` — where the value of a setting comes from.
- `pub enum SecretState` — what is known about a secret without showing it.
- [[Resolved]] — the settings in effect: for each one, the environment variable when it is set, otherwise the saved value, otherwise the default.
- `pub fn process_env(name: &str) -> Option<String>` — an environment variable of this process. What `Resolved::load` reads the environment with; a test passes its own function in its place.

And 18 more items.

## Depends on

- [[Error]] — uses `external`, `io`
- [[Key]] — uses `Key`, `path`
- [[Env Module]] — uses `legacy_name`
- [[Error Module]] — uses `Result`
- [[Settings]] — uses `Settings`

## Used by

- [[Settings Module (cw-server)]] — from `ADDRESS_KEYS`, `EMBEDDER_KEYS`, `change`, `checked`
- [[Resolved]] — from `Resolved`, `from_env`, `from_parts`, `load`
- [[Settings]] — from `clear`, `field`, `put`, `secret`
- [[cw-embed]] — from `EMBED_ENV`, `EMBED_MODEL_ENV`
- [[Server]] — from `key_env`, `url_env`
- [[Serve Module]] — from `run`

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

The unit tests inside `crates/cw-core/src/settings.rs` hold these promises:

- Every setting has its own variable and place in the file, and the embedding servers each have their own address and key.
- The variable wins, then the file, then the default.
- A legacy `CODEWIKI_` variable still sets its setting and the new name wins when both are set. A retired variable is reported under the prefix it is set with.
- A secret from the environment is used and not described. On Windows a saved secret is encrypted in the file and read back, and one that cannot be decrypted counts as missing.
- An update keeps what it does not touch, and a failed change writes nothing.
- A missing or damaged file loads as nothing saved, and the next save keeps the damaged one as `settings.broken.json`.
- The old writer's settings leave the file.
- A built-in embedder choice becomes `local` once, only what the model store wrote is deleted, and other choices are left alone.

The server tests in `crates/cw-server/tests/api/settings.rs` check the same settings through the settings endpoint: defaults and local server addresses show and nothing is written, a saved value shows as saved, a blank or null value falls back to the default, a setting from the environment (also under its legacy name) cannot be changed, a server that listens beyond this machine takes no changes, bad values are refused with nothing changed, and an API key is never returned (Windows only).

The hook suite, the agents test, the folder roots test and the `codelore-mcp` stdin test only start the real programs on a temporary data folder. They do not check these settings.

Left unprotected: the stamped version number and the log line for retired environment variables.

## Gotchas

- Unknown parts of the file are kept as they are, so an older program does not erase what a newer one wrote. The exception is the retired sections: every `update` takes them out, even when an older program wrote them back.
- `delete_models` removes only folders with a `manifest.json`, plus `.partial`. Other files in `models` stay, since a data folder may be shared.
- Retired environment variables are listed in `RETIRED_VARIABLES`. A program that finds one set says so in its log.
- mistral.rs has a URL setting but no key setting. Its server needs none by default.
- The default ports of LM Studio and mistral.rs are the same, so the two collide if both run on one machine.
- A file that cannot be read is moved to `settings.broken.json` on the next save, and a second broken file replaces the first.

## See also

- [[_index]]
- [[cw-core]]
