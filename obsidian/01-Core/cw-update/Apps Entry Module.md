---
tags: [core, cw-update, module]
---

# Apps Entry Module

> The setup program's entry in Windows Settings > Apps.

## What it does

The setup program shows CodeWiki in Windows Settings under Apps, with a version number. After the app updates itself, that number would go stale. This module writes the new version into the setup program's Apps entry, so Settings shows the version that is installed.

## Source

- `crates/cw-update/src/apps_entry.rs` — module `cw_update::apps_entry`

## How it works

`install` in [[cw-update]] calls `record_version` with `APPS_ENTRY`, the uninstall key under `HKEY_CURRENT_USER`. On Windows the key is opened for read and write, and `DisplayVersion` is set. The function returns `Ok(true)` when the entry existed and was updated, `Ok(false)` when there was no entry, and an error text when the write failed. Off Windows it always returns `Ok(false)`.

## Items

- `pub const APPS_ENTRY: &str` — the setup program's uninstall key under `HKEY_CURRENT_USER`.
- `pub fn record_version(key: &str, version: &str) -> Result<bool, String>` — write `version` as `DisplayVersion` of the Apps entry `key` under `HKEY_CURRENT_USER`. The key is opened, never created: an installation made by `install.cmd` has no entry and must not gain one. Returns whether the entry existed and was updated.

## Used by

- [[cw-update]] — from `install`

## Tested by

3 tests inline in `crates/cw-update/src/apps_entry.rs`.

```sh
cargo test -p cw-update --lib apps_entry::
```

## What the tests protect

The tests, all Windows only, run against a throwaway key under the current user's registry hive, which each test removes at the end.

- A missing entry is left alone: `record_version` answers `Ok(false)` and does not create the key. This guards the promise that an install made by `install.cmd` never gains an Apps entry.
- An existing entry gets the new `DisplayVersion`, and its other values, such as the display name, stay.
- The real key is the setup program's: it starts and ends as the setup program writes it.

Unprotected: the real key itself (tests never touch it), the error text when the write fails, for instance on a locked key, and the non-Windows function, which only returns `Ok(false)`. On other platforms no test of this module runs at all.

## Gotchas

- The key is opened, never created. An installation made by `install.cmd` has no entry and must not gain one, so a missing key is a quiet `Ok(false)`, not an error.
- Any failure to open the key counts as missing. Only a failed write is an error.
- The key name is the setup program's own id with the `_is1` suffix. Changing it detaches the entry from the setup program.

## See also

- [[_index]]
- [[cw-update]]
