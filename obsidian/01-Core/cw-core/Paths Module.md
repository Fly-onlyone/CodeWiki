---
tags: [core, cw-core, module]
---

# Paths Module

> Locations of per-user data.

## What it does

Says where CodeLore keeps per-user files and which file holds a repository's index. Every program (app, backend, MCP bridge, command line) calls `data_dir`, so they all find the same settings, logs, `backend.json` and indexes. It also carries the move from the folder names CodeLore had as CodeWiki to the new ones, so an upgraded user keeps their data.

## Source

- `crates/cw-core/src/paths.rs` — module `cw_core::paths`

## How it works

`data_dir` picks the first that applies: `CODELORE_DATA_DIR` (or the legacy `CODEWIKI_DATA_DIR`, used in Docker), then `%LOCALAPPDATA%` plus the app folder, then `$XDG_DATA_HOME` or `~/.local/share` plus a lower-case folder, and as a last resort `.codelore-data` in the working folder. Empty variables count as unset. A development build has folders of its own (`CodeLore-Dev`, `codelore-dev`), so a run from the sources never touches an installed copy.

The move. A program calls `move_legacy_folders` first in `main`; until then nothing is moved, so a test never touches the machine's folders. `data_dir` and `roaming_dir` then pass the old folder (`CodeWiki`) and the new one through `migrated`. When only the old exists, it is renamed. If the rename fails, the old folder is used for this run and a warning is logged. When both exist, the new one wins and the old is left alone. The app calls `move_legacy_folders_patiently`, which retries a refused rename for about five seconds through `rename_retrying`, since the old app may still hold a file while it ends. The retries stop as soon as the new folder exists or the old one is gone. A path given under the legacy variable that names the old default folder counts as the default and goes through the move (`names_legacy_default`), but the new variable naming the old folder is kept as a choice.

`repo_id` names a repository from its folder name plus the first 8 hex characters of a SHA-256 ([[Hash Module]]) of its full path. The path is made canonical, lower-cased and given forward slashes first, so `C:\Code\My Repo` and `c:/code/my repo/` give the same id. Other characters in the name become dashes. `index_path` is `<data dir>/index/<repo id>.db`.

`strip_verbatim` turns a `\\?\` path, as `canonicalize` returns it on Windows, back into the form people type.

## Items

- `pub const DATA_DIR_ENV: &str` — environment variable that overrides the data directory (used in Docker).
- `pub const APP_FOLDER: &str` — the name of CodeLore's folders under `%LOCALAPPDATA%` and `%APPDATA%`. A development build has folders of its own (`crate::DEV_BUILD`): a run from the sources would otherwise use, and on Quit stop, the backend of an installed CodeLore, and read and write its index and settings.
- `pub const LEGACY_APP_FOLDER: &str` — the name `APP_FOLDER` had when CodeLore was called CodeWiki. A folder of this name is renamed to the new one once (`migrated`); a later release removes the legacy names.
- `pub fn data_dir() -> PathBuf` — directory for indexes and backend state. `CODELORE_DATA_DIR` (or the legacy `CODEWIKI_DATA_DIR`) when set, otherwise `%LOCALAPPDATA%\CodeLore` on Windows and `$XDG_DATA_HOME/codelore` or `~/.local/share/codelore` elsewhere. A development build uses `CodeLore-Dev` and `codelore-dev` instead (`APP_FOLDER`). A folder left under the CodeWiki name is renamed on the first call (`migrated`), so every program reaches its data folder through the move before it opens a file there. A named folder is used as it is, but for the legacy default folder named under the legacy variable alone (`names_legacy_default`).
- `static MOVE: AtomicBool` — whether `move_legacy_folders` was called: only then is a folder moved. A test never calls it, so no test moves a folder of the machine it runs on.
- `pub fn move_legacy_folders()` — rename the data folder and the `%APPDATA%` folder from their CodeWiki names to the CodeLore ones (`migrated`), now and for every later call of `data_dir` and `roaming_dir`. Each program calls it first in `main`, before anything (its log, its instance lock, `backend.json`) opens a file in either folder.
- `pub fn move_legacy_folders_patiently()` — `move_legacy_folders`, trying a refused rename again for about five seconds (`PATIENT_ATTEMPTS` times, `PATIENT_PAUSE` apart) before it falls back to the old folder. The app calls it: CodeWiki 0.10's updater starts it and only then lets the old app end, which still holds files in the folder for a moment, and a fallback would keep the old folder for a run that may last weeks. The command line (a hook, with a time budget, at every session start of an agent) and the MCP server try once.
- `pub(crate) fn moving() -> bool` — whether a moved folder is asked for (`move_legacy_folders`).
- `fn data_dir_in(env: impl Fn(&str) -> Option<OsString>, migrate: bool) -> PathBuf` — `data_dir`, with the environment read through `env`; `migrate` says whether a folder under its legacy name is moved.
- `default_data_dir_in` — the default data folder, as `data_dir` gives it when no variable names one, with the environment read through `env`.
- `names_legacy_default` — whether the variable `suffix` names `legacy`, a default folder under its legacy name, under the legacy variable alone (`CODEWIKI_<suffix>` set, `CODELORE_<suffix>` not). Such a folder is no choice of the user's: a CodeWiki 0.10 program that still runs, its MCP bridge, passes its own default folder on to the backend it starts (`codewiki serve`, now CodeLore's), after CodeLore moved that folder. Taken as named, it would be made again and a second backend would index the same repositories. Read as the default instead, it goes through the move (`migrated`). The new variable naming the old folder stays a choice: CodeLore's app passes `CODELORE_DATA_DIR` to its backend, the old folder when its own move fell back to it.
- `pub(crate) fn default_folders(env: &impl Fn(&str) -> Option<OsString>) -> (PathBuf, PathBuf)` — the data folder the system's variables give, and the folder of the same place under its legacy name.
- `pub fn legacy_data_dir() -> PathBuf` — the data folder CodeWiki 0.10 used on this machine (`%LOCALAPPDATA%\CodeWiki`, `CodeWiki-Dev` for a development build), from the default roots: no override, no move. For a check whether an entry belongs to that copy.
- `pub fn roaming_dir() -> Option<PathBuf>` — CodeLore's folder under `%APPDATA%`, for the app's small settings and the error-report switch: `%APPDATA%\CodeLore` (`CodeLore-Dev` for a development build). A folder left under the CodeWiki name is renamed on the first call (`migrated`). `None` when `APPDATA` is not set.
- `fn roaming_dir_in(env: impl Fn(&str) -> Option<OsString>, migrate: bool) -> Option<PathBuf>` — `roaming_dir`, with the environment read through `env`; `migrate` says whether a folder under its legacy name is moved.
- `pub fn migrated(new: &Path, old: &Path) -> PathBuf` — the folder to use for `new`, once `old`, its legacy name, has been moved to it: `migrate_with` with a rename, done once per process for each folder. Later calls give the same answer without touching the disk.
- `pub fn repo_id(root: &Path) -> String` — stable identifier for a repository: its folder name plus a short hash of the full path, so two checkouts with the same name do not collide.
- `pub fn index_path(root: &Path) -> PathBuf` — path of the index database for a repository.
- `pub fn index_path_in(data_dir: &Path, root: &Path) -> PathBuf` — path of the index database for a repository under a given data directory.
- `pub fn strip_verbatim(path: &Path) -> PathBuf` — `path` as people read and type it: without the `\\?\` prefix that `canonicalize` adds on Windows. `\\?\C:\a` is `C:\a`, and `\\?\UNC\host\share` is `\\host\share`.

And 10 more items.

## Depends on

- [[Env Module]] — uses `LEGACY_PREFIX`, `PREFIX`, `var_os_with`
- [[cw-core]] — uses `DEV_BUILD`
- [[Hash Module]] — uses `sha256_hex`
- [[Logs Module]] — uses `note`
- [[Resolved]] — uses `load`

## Used by

- [[codelore-app]] — from `keep_agents_out`, `let_agents_in`, `main`, `reload_agent_projects`
- [[cw-client]] — from `check_remote`, `forget_remote`, `replace`, `save_remote`
- [[Service Module]] — from `open_existing_index_in`, `open_index`, `open_index_in`, `run_update`
- [[codelore]] — from `a_started_program_moves_only_the_folders_of_its_own_roots`, `main`, `seed`, `sentry_test`
- [[codelore-mcp]] — from `close_project`, `main`, `open_project`
- [[Workspace Module (commands)]] — from `all_contracts`, `workspace`
- [[Serve Module]] — from `lock`, `run`
- [[Logs Module]] — from `dir`, `dir_in`

## Tested by

20 tests inline in `crates/cw-core/src/paths.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/folder_roots.rs`

```sh
cargo test -p cw-core --lib paths::
cargo test -p codelore --test folder_roots
```

## What the tests protect

The unit tests inside `crates/cw-core/src/paths.rs` hold these promises:

- `repo_id` is stable (a path written with backslashes, capitals or a trailing slash gives the same id), safe as a file name, and differs for different folders.
- `data_dir` takes the named variable first, under either prefix with the new one winning, then the app folder. An empty variable counts as unset, and `XDG_DATA_HOME` is used when `LOCALAPPDATA` is missing. Without any home the relative fallback is used.
- Nothing moves until the program asks. An old folder alone is renamed, a sibling that only starts like it is never touched, and with both folders the new one is used. A failed rename leaves the old folder in use, and a lost race uses the new one.
- A named data folder skips the move. An old bridge that names the old default folder gets the moved one, while the new variable naming the old folder keeps it.
- A refused rename is retried only as often as asked, and the roaming folder moves the same way.
- A development build and a release build use their own folder names.

The test in `crates/codelore/tests/folder_roots.rs` (Windows only) starts the real `codelore` program with its own roots and checks that the legacy folders under those roots are moved with their contents, while folders outside the roots are left alone.

Left unprotected: the fallback when `canonicalize` fails, and the exact location of `index_path`.

## Gotchas

- A development build uses `CodeLore-Dev` or `codelore-dev` folders. Without this, a run from the sources would use, and on Quit stop, an installed CodeLore's backend and share its index and settings.
- Nothing moves a legacy folder unless the program called `move_legacy_folders` first. A program that opens a file before calling it works in the old place.
- `repo_id` is path-based. Moving a repository gives a new id and a new index.
- Case is folded, so two paths that differ only in case share an id, even on a case-sensitive disk.
- If `canonicalize` fails (the folder is gone), the path as given is used.

## See also

- [[_index]]
- [[cw-core]]
