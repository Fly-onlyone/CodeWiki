---
tags: [integration]
---

# windows_registry

> External crate `windows_registry`, imported by 4 source files.

## What it does

`windows_registry` reads and writes the Windows registry. CodeLore uses it in four places, always under the current user's hive, so no administrator rights are needed. One sets the app to start when you sign in. One gives Windows the name and icon for the app's notifications. One keeps the version shown in Settings > Apps up to date after an update. The fourth moves the entries that CodeWiki, the app's old name, left behind, so an installation updated from CodeWiki 0.10 keeps its settings under the new name.

## Used for

Imported by 4 source files. Main users:

- [[Apps Entry Module]] — imports `CURRENT_USER`
- [[Autostart Module]] — imports `CURRENT_USER`
- [[Identity Module]] — imports `CURRENT_USER`, `Key`, `Type`
- [[Legacy Entries Module]] — imports `CURRENT_USER`

## Configuration

- `crates/cl-update/Cargo.toml`, `crates/codelore-app/Cargo.toml` — declare the dependency: version `0.101`, locked `0.101.0`

## Wire-up

The [[Autostart Module]] writes one value named `CodeLore` under the user's `Run` key. Its text is the quoted program path of `codelore-app.exe` plus `--tray`. That value is the whole setting. `enabled` reads it and `matches` compares it with this installation's command, ignoring case. A value named `CodeWiki` that starts `codewiki-app.exe` of the same installation counts as on too (`matches_legacy`). `set` always removes it, and `migrate` moves it to the new name.

The [[Identity Module]] writes `DisplayName` and `IconUri` under the key for the app's notification id. `stale` finds which values are missing or differ, and `update` writes only those. The name is a plain string and the icon path is an expandable string, as Microsoft's example does.

The [[Apps Entry Module]] opens the setup program's uninstall key and sets `DisplayVersion`.

The [[Legacy Entries Module]] runs `migrate_installed` at start, once the app runs from an installation and `codelore-app.exe` is in its folder. It moves the `Run` value, removes the old notification identity `CodeWiki.App` (or `CodeWiki.App.Dev`) when its icon is a file of CodeWiki's data folder, moves the Start Menu shortcut to `CodeLore.lnk`, and gives the Apps entry CodeLore's name, icon and publisher, only when its `InstallLocation` is this installation. The shortcut and the Run value are written before the old ones are removed. `identity.rs` registers `CodeLore.App` later, before the first notification.

## Auth mode

No sign-in. Access is the signed-in Windows user's own registry hive.

## Gotchas

- `record_version` opens the key and never creates it. An install made by `install.cmd` has no entry and must not get one, so the call returns false. The legacy Apps step opens it the same way.
- Autostart works only for an installed copy. A build in the target folder would leave a value pointing at a path that may vanish.
- The app does not read the Startup apps switch in Windows Settings. If the user turns it off there, the app still reports the setting as on.
- The legacy migration touches only entries of this installation. A `CodeWiki` value or shortcut that starts a program elsewhere, an Apps entry installed elsewhere, and an old identity whose icon is not in CodeWiki's data folder are left alone.
- Nothing is moved while `codelore-app.exe` is missing from the installation. An undone update swap can leave only the old program, and moved entries would then start nothing.
- Every step finds nothing to do once it is done, so the migration can run at each start. A failure keeps the old entry and the next start tries again.
- Tests use their own keys under a test path and remove them, never the real Run key.
- Outside Windows, `record_version` does nothing and returns false.

## See also

- [[_index]]
