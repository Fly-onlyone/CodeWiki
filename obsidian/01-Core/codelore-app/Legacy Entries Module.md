---
tags: [core, codelore-app, module]
---

# Legacy Entries Module

> The Windows entries a CodeWiki installation left under its old name.

## What it does

CodeLore was called CodeWiki. An installation of CodeWiki 0.10 updates itself to CodeLore with its own updater, which only swaps the program files. The entries that its install script and setup program made in Windows keep the old name. This module moves them to the new name when the app starts, so that the start at sign-in, the notification header, the Start Menu shortcut and the entry in Settings > Apps all show CodeLore, and the user loses no setting.

## Source

- `crates/codelore-app/src/legacy_entries.rs` — module `codelore_app::legacy_entries`

## How it works

`migrate_installed` runs once the app runs from an installation and after the recovery of a cut-short update. It first checks `program_in_place`: `codelore-app.exe` must be in the installation folder, or nothing moves and the app only logs that CodeWiki's entries stay.

`migrate` then does four steps and returns one line for each that did something or failed:

1. The `Run` value is moved by `autostart::migrate`.
2. CodeWiki's notification identity is removed, but only when its `IconUri` names a file directly inside CodeWiki's data folder (`icon_in_folder`). The new identity is registered later by the identity module.
3. `move_shortcut` reads `CodeWiki.lnk` in the Start Menu. `shortcut_move` returns nothing unless the shortcut starts `codewiki-app.exe` of this installation. Otherwise it decides: write `CodeLore.lnk` with the old arguments and folder, then delete the old file, or just delete it if the new one exists.
4. `rename_apps_entry` opens the setup program's uninstall key and sets `DisplayName`, `DisplayIcon` and `Publisher`, but only the ones that differ, and only if `InstallLocation` says the entry belongs to this installation.

Each step writes the new entry before it removes the old one. `Places` holds the registry keys and folders, so tests can point at keys of their own.

## Items

- `const RUN_KEY: &str` — the key whose values Windows runs at sign-in.
- `const LEGACY_IDENTITY: &str` — CodeWiki's notification identity; a development build had its own.
- `const LEGACY_SHORTCUT: &str` — the shortcuts, in the user's Start Menu folder.
- `const SHORTCUT_DESCRIPTION: &str` — the description `install.ps1` gives the shortcut.
- `const LEGACY_PROGRAM: &str` — the programs CodeWiki's entries and CodeLore's start.
- `const APPS_NAME: &str` — the name the setup program gives the Apps entry (`UninstallDisplayName`).
- `const APPS_PUBLISHER: &str` — the publisher the setup program gives the Apps entry (`AppPublisher`).
- `struct Places` — where the entries are: Windows' own places, or a test's.
- `pub fn migrate_installed(install: &Path)` — move CodeWiki's entries of the installation in `install`, which this app runs from. Blocks: the shell's calls may take a moment. Call it once the recovery of a cut-short update is over (`cl_update::recover_and_clean`): undoing CodeWiki 0.10's swap puts `codelore-app.exe` back in the stage folder, and entries moved to it then would start nothing while CodeWiki's are gone. Nothing is moved unless `program_in_place`.
- `fn program_in_place(install: &Path) -> bool` — whether `codelore-app.exe`, which the moved entries start, is in `install`.
- `fn migrate(install: &Path, places: &Places) -> Vec<Result<String, String>>` — move every entry in `places` for the installation in `install`. Returns what was done and what failed, one line each; nothing when there was nothing to do.
- `fn icon_in_folder(icon: Option<&str>, dir: &Path) -> bool` — whether the identity's `IconUri`, as the registry holds it (not expanded), names a file directly inside `dir`, CodeWiki's data folder, which is how CodeWiki 0.10 wrote it. Another copy's names another folder; without a value there is no telling. Case does not matter.
- `fn is_program(path: &Path, install: &Path, program: &str) -> bool` — whether `path` is `program` in `install`. Windows reads paths without regard to case.
- `enum ShortcutMove` — what to do with CodeWiki's shortcut, `old`, when CodeLore's is there (`new_exists`) or not.
- `fn shortcut_move(install: &Path, old: &Shortcut, new_exists: bool) -> Option<ShortcutMove>` — the move for CodeWiki's shortcut `old` of the installation in `install`; `None` for one that starts another copy. The new one starts CodeLore's app with the old one's arguments and in its folder, the installation when it named none.
- `fn move_shortcut(install: &Path, menu: &Path) -> Option<Result<String, String>>` — move CodeWiki's shortcut in `menu` to CodeLore's name; `None` when there is nothing to move.
- `apps_values` — the values the Apps entry needs for the installation in `install`, of those it does not hold: `name` and `icon` are what it holds. Nothing unless the entry says it was installed elsewhere or says nothing (`location`, Inno Setup's `InstallLocation`, which it always writes and which ends in a backslash).
- `fn rename_apps_entry(install: &Path, key: &str) -> Option<Result<String, String>>` — give the setup program's Apps entry `key` CodeLore's name, icon and publisher. The key is opened, never made: an installation by `install.cmd` has none.

And 2 more private items with no comment.

## Depends on

- [[Win32 Module]] — uses `Shortcut`, `read_shortcut`, `write_shortcut`
- [[cl-core]] — uses `DEV_BUILD`
- [[Paths Module]] — uses `legacy_data_dir`
- [[Apps Entry Module]] — uses `APPS_ENTRY`
- [[Autostart Module]] — uses `migrate`

## Used by

- [[codelore-app]] — from `start_updates`

## Tested by

7 tests inline in `crates/codelore-app/src/legacy_entries.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app legacy_entries::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests that check this module are inside `crates/codelore-app/src/legacy_entries.rs`. They use a registry key of their own and temporary folders, never Windows' own places.

They hold these promises:

- CodeWiki's shortcut becomes CodeLore's in the same folder, with the same arguments. A shortcut that names no folder gets the installation's. One that starts another copy is not touched.
- The Apps entry gets CodeLore's name, icon and publisher once and not again. An entry with no install location, or one for another folder, is left as it is.
- With every old entry in place, one run moves all four and a second does nothing.
- The old identity is removed only when its icon is directly in CodeWiki's data folder, whatever the letter case. Another folder, a sub folder or no icon keeps it.
- The move waits until `codelore-app.exe` is in the installation. A run with nothing to move does not create the Apps key.

The file `crates/codelore-app/src/app/tests.rs` is listed as reaching this code, but it asserts nothing about it.

Unprotected: Windows' real keys, `migrate_installed` itself, and the rule that a failed step keeps the old entry for the next start. No test makes a registry write or a shortcut write fail.

## Gotchas

- An entry of another copy is left alone: a value or shortcut that starts a program elsewhere, or an Apps entry installed elsewhere.
- The Apps key is opened and never created, because an install made by `install.cmd` has no such entry.
- Call it only after `cl_update::recover_and_clean`. Undoing an update swap can put `codelore-app.exe` back in the stage folder, and entries moved then would start nothing.
- The call blocks while the shell reads and writes shortcuts.
- A development build has its own identity name, `CodeWiki.App.Dev`.

## See also

- [[_index]]
- [[codelore-app]]
