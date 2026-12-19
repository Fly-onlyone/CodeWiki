---
tags: [core, cw-core, module]
---

# Paths Module

> Locations of per-user data.

## What it does

Says where CodeWiki keeps per-user files and which file holds a repository's index. Every program (app, backend, MCP bridge, command line) calls `data_dir`, so they all find the same settings, logs, `backend.json` and indexes.

## Source

- `crates/cw-core/src/paths.rs` — module `cw_core::paths`

## How it works

`data_dir` picks the first that exists: `CODEWIKI_DATA_DIR` (used in Docker), then `%LOCALAPPDATA%` plus the app folder, then `$XDG_DATA_HOME` or `~/.local/share` plus a lower-case folder, and as a last resort `.codewiki-data` in the working folder. Empty variables count as unset.

`repo_id` names a repository from its folder name plus the first 8 hex characters of a SHA-256 ([[Hash Module]]) of its full path. The path is made canonical, lower-cased and given forward slashes first, so `C:\Code\My Repo` and `c:/code/my repo/` give the same id. Characters other than letters, digits, dash and underscore in the name become dashes. `index_path` is `<data dir>/index/<repo id>.db`.

## Items

- `pub const DATA_DIR_ENV: &str` — environment variable that overrides the data directory (used in Docker).
- `pub const APP_FOLDER: &str` — the name of CodeWiki's folders under `%LOCALAPPDATA%` and `%APPDATA%`. A development build has folders of its own (`crate::DEV_BUILD`): a run from the sources would otherwise use, and on Quit stop, the backend of an installed CodeWiki, and read and write its index and settings.
- `const UNIX_FOLDER: &str` — `APP_FOLDER` as it is spelled under `$XDG_DATA_HOME` and `~/.local/share`.
- `pub fn data_dir() -> PathBuf` — directory for indexes and backend state. `CODEWIKI_DATA_DIR` when set, otherwise `%LOCALAPPDATA%\CodeWiki` on Windows and `$XDG_DATA_HOME/codewiki` or `~/.local/share/codewiki` elsewhere. A development build uses `CodeWiki-Dev` and `codewiki-dev` instead (`APP_FOLDER`).
- `fn data_dir_from(env: impl Fn(&str) -> Option<OsString>) -> PathBuf` — `data_dir`, with the environment read through `env`.
- `pub fn repo_id(root: &Path) -> String` — stable identifier for a repository: its folder name plus a short hash of the full path, so two checkouts with the same name do not collide.
- `pub fn index_path(root: &Path) -> PathBuf` — path of the index database for a repository.
- `pub fn index_path_in(data_dir: &Path, root: &Path) -> PathBuf` — path of the index database for a repository under a given data directory.

## Depends on

- [[cw-core]] — uses `DEV_BUILD`
- [[Hash Module]] — uses `sha256_hex`

## Used by

- [[codewiki-app]] — from `keep_agents_out`, `let_agents_in`, `reload_agent_projects`, `reload_auto_explain`
- [[cw-client]] — from `check_remote`, `forget_remote`, `save_remote`, `saved_remote`
- [[Service Module]] — from `open_existing_index_in`, `open_index`, `open_index_in`, `run_update`
- [[codewiki-mcp]] — from `close_project`, `open_project`
- [[Workspace Module (commands)]] — from `all_contracts`, `workspace`
- [[Proposal Review Module]] — from `load`, `save`
- [[Repos Module]] — from `add`, `main_of`
- [[Bridge]] — from `call`, `screen`

## Tested by

4 tests inline in `crates/cw-core/src/paths.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/proposals_cli.rs`
- [[Tests of cw-client]] — `crates/cw-client/tests/log_secrets.rs`
- [[Tests of cw-embed]] — `crates/cw-embed/tests/wire.rs`
- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/agents.rs`, `crates/cw-server/tests/api/proposals.rs`, `crates/cw-server/tests/api/settings.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`
- and 12 more

```sh
cargo test -p cw-core --lib paths::
cargo test -p codewiki --test proposals_cli
cargo test -p cw-client --test log_secrets
cargo test -p cw-embed --test wire
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
cargo test -p cw-wiki --test agentdocs
```

## What the tests protect

The unit tests inside `crates/cw-core/src/paths.rs` hold these promises:

- `repo_id` is stable (a path written with backslashes, capitals or a trailing slash gives the same id), safe as a file name, and differs for different folders.
- `data_dir` takes the variable first, then the app folder. An empty variable counts as unset, and `XDG_DATA_HOME` is used when `LOCALAPPDATA` is missing.
- A development build keeps folders and a name of its own, and a release build uses the installed folders and name. This keeps a run from the sources away from an installed CodeWiki's backend and index.

The suites that list this module (`crates/cw-server/tests/api/settings.rs`, `crates/cw-server/tests/api/agents.rs`, `crates/cw-server/tests/embed_job.rs`, `crates/codewiki/tests/proposals_cli.rs` and others) reach it indirectly. They pass a temporary folder as the data folder, as `CODEWIKI_DATA_DIR` or as a field of the server's state, and then code finds its index and files there. The agent routes tests, for one, register a repository, update it, and read the index and the vault of that repository from the temporary data folder, and one test reads the vault's manifest by its path in the repository. The settings tests check that `settings.json` appears in the data folder only after a save and never after a read. That shows the override works in practice. The suites check their own behaviour, not the paths.

Left unprotected: the last fallbacks (`HOME`, then `.codewiki-data`), the fallback when `canonicalize` fails, and the exact location of `index_path`.

## Gotchas

- A development build uses `CodeWiki-Dev` or `codewiki-dev` folders. Without this, a run from the sources would use, and on Quit stop, an installed CodeWiki's backend and share its index and settings.
- `repo_id` is path-based. Moving a repository gives a new id and a new index.
- Case is folded, so two paths that differ only in case share an id, even on a case-sensitive disk.
- If `canonicalize` fails (the folder is gone), the path as given is used.

## See also

- [[_index]]
- [[cw-core]]
