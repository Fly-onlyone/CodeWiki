---
tags: [core, codelore-app, module]
---

# Identity Module

> The name and the icon Windows shows above the app's notifications.

## What it does

A Windows notification shows a name and an icon in its header. For an app without a package, Windows takes both from the registry, under a key named by the app's id. GPUI writes the name only, so the header had no icon. This module fills that gap: it saves the app's logo as a PNG in the data folder and writes the name and the icon path to the registry key. It runs just before the app's first Windows notification.

## Source

- `crates/codelore-app/src/identity.rs` — module `codelore_app::identity`

## How it works

`AppView::show_system_notification` calls `register` once per process. `register` first calls `write_icon`, which writes `notification-icon.png` to the data folder unless the file already holds the same bytes. It then opens `Software\Classes\AppUserModelId\<id>` under the current user and calls `update`.

`update` asks `stale` which of the two wanted values (`DisplayName` and `IconUri`) the key lacks or holds differently, and writes only those. `read` reports both the text and the registry type, because the type counts too. `register` returns what it wrote, an empty list when all was in place, so a second run changes nothing.

## Items

- `pub const ICON_FILE: &str` — the file the logo is written to, in the data folder.
- `pub struct Text` — A string value of the key, as the registry holds it.
- `pub fn wanted(name: &str, icon: &Path) -> [(&'static str, Text); 2]` — the values the key must hold for an app named `name` whose icon is the file `icon`.
- `stale` — the values of `wanted` the key does not hold as they are: missing, or with other text, or of the other type. `current` reads a value by name.
- `pub fn register(id: &str, name: &str, logo: &[u8]) -> Result<Vec<&'static str>, String>` — have Windows show `name` and `logo` above the notifications of the app `id`. Returns what was written: the icon file, the names of the values, or nothing when all was in place.
- `fn write_icon(dir: &Path, logo: &[u8]) -> Result<(PathBuf, bool), String>` — write `logo` to `ICON_FILE` in `dir`, unless the file already holds it. Returns the file's full path, which `IconUri` needs, and whether it was written.
- `fn update(key: &Key, wanted: &[(&'static str, Text)]) -> Result<Vec<&'static str>, String>` — write the values of `wanted` that `key` does not hold as they are. Returns their names.
- `fn read(key: &Key, name: &str) -> Option<Text>` — the string value `name` of `key`; `None` when it is missing or not a string.

## Depends on

- [[Paths Module]] — uses `data_dir`

## Used by

- [[codelore-app]] — from `register_identity`

## Tested by

4 tests inline in `crates/codelore-app/src/identity.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app identity::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests that check this module are unit tests inside `crates/codelore-app/src/identity.rs`. Two are pure and two touch the machine: one uses a registry key of its own under the current user, one a temporary folder. Both clean up.

They hold these promises:

- `wanted` names the app with `DisplayName` as a plain string and the icon with `IconUri` as an expandable string holding the full path.
- `stale` reports only what is missing or different: a key GPUI made lists only the icon, an empty key lists both, a complete key lists nothing, and a value of the other type or a path from another data folder counts as stale.
- `update` writes both values the first time, writes nothing the second time, and the values read back with the same text and type.
- `write_icon` returns an absolute path, writes the file the first time, skips it when the bytes are the same, and rewrites it when they change.

The file `crates/codelore-app/src/app/tests.rs` is listed as reaching this code, but it asserts nothing about notification identity.

Unprotected: `register` itself. It joins the data folder, the real registry key of the app id and the two steps, and no test runs it, since that would write to the key Windows reads. The error paths, such as a registry that refuses a write, are not tried. Nothing checks that Windows shows the icon: only a real notification does.

## Gotchas

- `DisplayName` must be a plain string (`REG_SZ`), as GPUI writes it. `IconUri` is an expandable string (`REG_EXPAND_SZ`), as Microsoft's example writes it. A value of the wrong type counts as stale and is rewritten, so the two writers do not take turns.
- `IconUri` needs the icon's full path, so `write_icon` makes the path absolute. If the data folder moves, the value is stale and is written again.
- A failure only loses the icon. The caller logs a warning and the notification still shows.
- The registration happens at the first notification, not at start. The same id decides which taskbar button the window belongs to, so a run that never notifies keeps the button Windows gave it.
- `uninstall.ps1` removes the key and the icon file. Keep that script in step if the key path changes.

## See also

- [[_index]]
- [[codelore-app]]
