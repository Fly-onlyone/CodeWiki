---
tags: [core, codelore-app, module]
---

# Prefs Module

> Small per-user settings, one value per file under `%APPDATA%\CodeLore` (`CodeLore-Dev` for a development build, `cl_core::paths::APP_FOLDER`).

## What it does

This is the app's tiny settings store. Each setting is one text file named after the setting, in the per-user app folder under APPDATA. Theme, motion, zoom, panes, the recent project list and update checks all keep their choice here. Losing a preference must never stop the app, so reads and writes never raise errors.

## Source

- `crates/codelore-app/src/prefs.rs` — module `codelore_app::prefs`

## How it works

`dir` asks `cl_core::paths::roaming_dir` for the folder. That function builds it from the APPDATA variable and the app folder name, and the first call renames a folder left under the old CodeWiki name to the CodeLore name. `read`, `write` and `remove` each call `dir` and then a private twin (`read_in`, `write_in`, `remove_in`) that takes the folder as an argument. The twins exist so tests can use a temporary folder.

`write_in` creates the folder if needed, then writes the file name plus .txt. `read_in` trims the text and treats an empty result as not set. `remove_in` deletes the file.

## Items

- `pub fn dir() -> Option<PathBuf>` — the settings directory, or `None` when the system does not say where application data goes. A folder left under the CodeWiki name is renamed on the first call (`cl_core::paths::roaming_dir`).
- `pub fn read(name: &str) -> Option<String>` — the value of the setting `name`, trimmed. `None` when it is not set or is empty.
- `pub fn write(name: &str, value: &str)` — remember `value` for the setting `name`.
- `pub fn remove(name: &str)` — forget the setting `name`. A setting that was never written is already forgotten.
- `fn file(dir: &Path, name: &str) -> PathBuf` — private function, returns `PathBuf`; called by `read_in`, `remove_in`, `write_in`.
- `fn read_in(dir: &Path, name: &str) -> Option<String>` — private function, returns `Option<String>`; called by `read`.
- `fn write_in(dir: &Path, name: &str, value: &str)` — private function; called by `write`.
- `fn remove_in(dir: &Path, name: &str)` — private function; called by `remove`.

## Depends on

- [[Paths Module]] — uses `roaming_dir`

## Used by

- [[Startup Module]] — from `keep_recent`, `open_last`, `recent`, `remember`
- [[Sidebar Tree Module]] — from `load`, `remember`, `set_remember`, `store`
- [[Update Module]] — from `auto_check`, `check`, `due`, `set_auto_check`
- [[codelore-app]] — from `after_hide`, `main`, `run_settings_action`
- [[Tab Prefs Module]] — from `init`, `set_new_tab`, `set_tabs`
- [[Themes Module]] — from `init`, `select`, `user_theme_dir`
- [[Backdrop Module]] — from `init`, `set_shown`
- [[Motion Module]] — from `init`, `set`

## Tested by

7 tests inline in `crates/codelore-app/src/prefs.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app prefs::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/prefs.rs` run the folder-taking twins (`read_in`, `write_in`, `remove_in`) against a scratch folder under the system temp folder, which each test deletes at its end. They hold these promises:

- A written value reads back, and a later write replaces it.
- Writing creates the folder, also a nested one that does not exist yet.
- A setting never written reads as not set, and one setting does not leak into another.
- Whitespace around a value is dropped, and a blank value reads as not set.
- Removing a setting makes it not set, and removing a missing one, or from a folder that does not exist, raises no error.
- Each setting is one file named after it with the extension `.txt`.

The app tests in `crates/codelore-app/src/app/tests.rs` and the settings page tests in `crates/codelore-app/src/settings_pages/tests/mod.rs` read and write no setting. The settings page tests hand the page ready-made values, such as whether the backdrop or tabs are on, so they pin how a choice is shown, not how it is stored.

Unprotected: `dir`, `read`, `write` and `remove`, the public functions. No test here sets APPDATA or checks the app folder name, so the path to the real folder, the rename of the old CodeWiki folder, and the silent do-nothing when APPDATA is missing are unchecked. A failed write (a read-only folder, a full disk) is not tested either.

## Gotchas

- If APPDATA is not set, `dir` gives nothing. Then reads return not set and writes do nothing, silently.
- Write errors are thrown away on purpose. A setting can fail to save with no sign.
- A blank value reads back as not set, so an empty string cannot be told from a removed setting.
- Values are trimmed on read, so leading and trailing spaces are lost.
- A development build uses a different folder name, so its settings do not mix with an installed copy's.

## See also

- [[_index]]
- [[codelore-app]]
