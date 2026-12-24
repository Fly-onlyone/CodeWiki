---
tags: [core, codelore-app, module]
---

# Autostart Module

> Starting the app when the user signs in to Windows.

## What it does

This module is the single switch for starting the app when the user signs in to Windows. Windows runs what the values under the user's `Run` key say, and the app's value is its program with `--tray`, so that it starts in the tray with no window. That value is the whole setting: no file beside it can disagree, and whoever removes it by hand, or with `uninstall.ps1`, has turned the setting off.

Only an installed copy offers the switch. A build from the sources would leave a value that names a program in `target\`, which the next build replaces or a cleanup deletes.

An app updated from CodeWiki, as CodeLore was called, may still carry CodeWiki's value. The module counts it as on and moves it to the new name.

Windows has a second switch, "Startup apps" in its settings and the Task Manager, which stops a program from starting without touching this value. The app does not read it, so off there, the setting here still says on.

## Source

- `crates/codelore-app/src/autostart.rs` — module `codelore_app::autostart`

## How it works

The whole setting is one registry value, `CodeLore`, under the user's `Run` key. Its data is `command`: the quoted path of `codelore-app.exe` in the installation folder, then `--tray`. CodeWiki wrote a value named `CodeWiki` that names `codewiki-app.exe`; the program under the old name starts this one.

Reading: `enabled` asks `installed_dir` in [[cl-update]] for the installation folder. A copy that is not installed has none, so `enabled` answers `None` and the settings page does not offer the switch. Otherwise `enabled_in` is true when `matches` accepts the new value or `matches_legacy` accepts the old one. Both compare ignoring case and outer spaces.

Writing: `set(true)` writes `command`; `set(false)` calls `remove`, which does nothing when the value is absent. Either way CodeWiki's value is removed. Errors come back as text for the settings page to show.

`migrate` moves an old value to the new one when it starts this installation. It writes the new value first and removes the old one second, so a failure leaves the old one and the next start tries again. An old value that starts another copy is left alone.

The app view calls `enabled` to draw the switch and to match palette entries, and calls `set` when the user flips the switch. The [[Legacy Entries Module]] calls `migrate`.

## Items

- `const RUN_KEY: &str` — the key whose values Windows runs at sign-in, under the user's hive.
- `const VALUE: &str` — the name of the app's value.
- `const PROGRAM: &str` — the program's file name in an installation.
- `const LEGACY_VALUE: &str` — the value and the program of CodeWiki, as CodeLore was called.
- `pub fn command(install: &Path) -> String` — what Windows is to run for the installation in `install`: the program, quoted because the folder may hold a space, started for the tray.
- `fn legacy_command(install: &Path) -> String` — what CodeWiki wrote for the installation in `install`.
- `fn command_of(install: &Path, program: &str) -> String` — private function, returns `String`; called by `command`, `legacy_command`.
- `pub fn matches(value: Option<&str>, install: &Path) -> bool` — whether `value`, as read from the `Run` key, starts the installation in `install`. Windows reads paths without regard to case. A value that starts another copy is not this installation's setting.
- `pub fn matches_legacy(value: Option<&str>, install: &Path) -> bool` — `matches` for the value CodeWiki wrote: its program under the old name.
- `fn same(value: Option<&str>, command: &str) -> bool` — private function, returns `bool`; called by `matches`, `matches_legacy`.
- `pub fn enabled() -> Option<bool>` — whether Windows starts this installation at sign-in, by its value or by CodeWiki's. `None` for a copy that is not installed, which cannot be started this way.
- `fn enabled_in(key: &str, install: &Path) -> bool` — private function, returns `bool`; called by `enabled`.
- `pub fn set(on: bool) -> Result<(), String>` — turn the start at sign-in on or off for this installation. Either way CodeWiki's value goes: on, the app's own takes its place.
- `fn set_in(key: &str, install: &Path, on: bool) -> Result<(), String>` — private function, returns `Result<(), String>`; called by `set`.
- `pub fn migrate(key: &str, install: &Path) -> Result<bool, String>` — move CodeWiki's value for the installation in `install` to the app's own under `key`, so that the start at sign-in stays on exactly when it was. The app's value is written before the old one goes: a failure leaves the old one, and the next start tries again. A CodeWiki value that starts another copy is left alone. Returns whether a value was moved.
- `fn read(key: &str, value: &str) -> Option<String>` — private function, returns `Option<String>`; called by `enabled_in`, `migrate`, `remove`.
- `fn write(key: &str, value: &str, command: &str) -> Result<(), String>` — private function, returns `Result<(), String>`; called by `migrate`, `set_in`.
- `fn remove(key: &str, value: &str) -> Result<(), String>` — private function, returns `Result<(), String>`; called by `migrate`, `set_in`.

And 1 more private item with no comment.

## Depends on

- [[cl-update]] — uses `installed_dir`

## Used by

- [[codelore-app]] — from `palette_matches`, `run_action_with`, `settings_doc`
- [[Legacy Entries Module]] — from `migrate`

## Tested by

6 tests inline in `crates/codelore-app/src/autostart.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app autostart::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The inline tests hold these promises. The command written is the quoted path of the installed program, with `--tray`, even when the folder holds a space. A value counts as this installation's setting only when it starts this installation's program with the tray flag: case and outer spaces do not matter, but another copy, the program without the flag, an empty value or no value all count as off. CodeWiki's value counts only for its own program name and this installation. The setting is one registry value that can be written, read back and removed, and removing what is absent is no error. The move of CodeWiki's value happens once, keeps the setting on or off, and leaves another copy's value alone. Turning the setting on or off also drops CodeWiki's value.

The registry tests use keys of their own under `Software\CodeLore-test-` and clean them up, never the real `Run` key.

The tests of the app view, `crates/codelore-app/src/app/tests.rs`, check window layout, focus, the recent list and start arguments. I found no check there of anything in this module.

Left unprotected: `enabled` and `set`, which tie the setting to the installation folder, are not run by any test, so the refusal for a copy that is not installed is unchecked. That Windows really starts the program at sign-in is not tested either.

## Gotchas

- Only an installed copy can use it. From a source build, `set` refuses, so no value naming a file in `target\` is left behind.
- `matches` is strict on purpose. A value that starts another copy, or the same program without `--tray`, counts as off for this installation.
- Windows' own "Startup apps" switch is not read. If the user turns it off there, the setting here still says on, though nothing starts.
- Deleting the value by hand or with `uninstall.ps1` turns the setting off. No other file holds a second copy of the state.
- The names `CodeWiki` and `codewiki-app.exe` stay in the code on purpose: an installation updated from 0.10 still has them until `migrate` runs.
- The registry tests work on their own keys and remove them afterwards, never the real `Run` key.

## See also

- [[_index]]
- [[codelore-app]]
