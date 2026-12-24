---
tags: [core, codelore-app, module]
---

# Tray Module

> The app's icon in the notification area, with its tooltip and its menu.

## What it does

The app keeps running when its window closes, and this icon in the notification area is then all of it that shows. A left click brings the window back. A right click opens a menu that says what the app is doing and offers a few commands: open, sync, recent repositories, settings, check for updates, quit.

The module has two parts. Plain functions turn a `Snapshot` of the app into rows and a tooltip, so a test can check them without Windows. The `Tray` type owns the real icon and menu and keeps them in step with new snapshots.

## Source

- `crates/codelore-app/src/tray.rs` — module `codelore_app::tray`

## How it works

The app builds a `Snapshot` (open repository, state words, MCP words, whether sync can run, recent folders, a newer version if found). `rows` turns it into the menu as plain data: three labels, a version or update row, Open (worded with the app's name), Update wiki now, Recent repositories, Settings, Check for updates, Quit.

`Tray::new` creates the real menu from those rows, loads the icon from the program's resources, sets the tooltip, and installs three callbacks. `on_touch` is called when any mouse button goes down on the icon (`touches`), before the menu opens; the app uses it to wake from efficiency mode (see [[Efficiency Module]]). A left click or double click (`shows_window`) calls `on_show`. A menu row calls `on_command` with the `Command` decoded from the row's id. Right click opens the menu by itself.

`Tray::refresh` compares new rows with the old ones and changes only rows that differ: text, enabled state, or the recent submenu's items (the submenu is greyed when it is empty). The tooltip is updated only when it changes. `menu_text` doubles `&` so Windows does not read it as an underline marker. `recent_label` shows a folder's name, then its parent in brackets. The toolbar's Open recent menu in [[codelore-app]] uses the same label and the same cap, `RECENT_ROWS`, so the two lists read alike.

## Items

- `const ICON_RESOURCE: u16` — the icon in the program's resources (`resources/windows_resource.rs`).
- `const ICON_NAME: &str` — what Windows calls the icon.
- `pub const RECENT_ROWS: usize` — how many repositories "Recent repositories" lists.
- `pub enum Command` — what a row of the menu asks the app to do.
- `pub struct Snapshot` — what the tray shows of the app, at one moment.
- `pub enum Row` — one row of the menu.
- `pub fn rows(snapshot: &Snapshot) -> Vec<Row>` — the menu for `snapshot`, top to bottom. The rows are always the same, in the same order; only their words, whether they can be chosen and the folders under "Recent repositories" change. `Tray::refresh` relies on it.
- `pub fn tooltip(snapshot: &Snapshot) -> String` — the tooltip for `snapshot`.
- `pub fn recent_label(path: &str) -> String` — how a folder reads under "Recent repositories", and in the toolbar's Open recent menu: its name, then where it is, since two folders may share a name.
- `fn menu_text(text: &str) -> String` — `text` as a menu shows it: Windows reads `&` as "underline the next letter", so one that is meant is doubled.
- `enum Item` — the row of the real menu that stands for a `Row`.
- `pub struct Tray` — the icon, for as long as it lives; dropping it takes the icon away.
- `fn fill_recent(submenu: &Submenu, folders: &[(Command, String)]) -> Result<(), String>` — private function, returns `Result<(), String>`; called by `Tray::new`, `Tray::refresh`.
- `fn touches(event: &TrayIconEvent) -> bool` — whether a button went down on the icon: the user is about to use the app, through its menu or its window.
- `fn shows_window(event: &TrayIconEvent) -> bool` — whether a click on the icon asks for the window: the left button, let go, or a double click with it. The right button opens the menu by itself.

## Depends on

- [[cl-core]] — uses `APP_NAME`, `VERSION`
- [[Status Module]] — uses `tooltip`
- [[Win32 Module]] — uses `keep_open`

## Used by

- [[codelore-app]] — from `AppView`, `Event`, `run_tray_command`, `start_tray`
- [[Menus Module]] — from `recent_menu_entries`

## Tested by

9 tests inline in `crates/codelore-app/src/tray.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app tray::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests inside `crates/codelore-app/src/tray.rs` cover the plain functions only: they build a `Snapshot` and check the rows, labels and click rules without Windows. They hold these promises:

- The menu opens with the repository, the state and the MCP words, then the version row and a separator. With no repository it says so. Quit is the last row.
- With no newer release the version row names the app and version and is greyed. A newer release takes its place and is enabled.
- Update wiki now is enabled only when sync can run.
- The rows keep the same kinds in the same order whatever the app does, which `Tray::refresh` relies on.
- Recent repositories are capped at `RECENT_ROWS` and named by folder and place; `recent_label` copes with a trailing slash, forward slashes and a bare name.
- A row id decodes back to its `Command`, and an unknown id or a bare number gives nothing.
- `menu_text` doubles an ampersand.
- Only a left button released, or a left double click, asks for the window.
- Any button pressed on the icon, left or right, touches the app; a release does not.

`crates/codelore-app/src/app/tests.rs` holds the toolbar's Open recent menu to the tray's rules: the same label, the same cap of `RECENT_ROWS`, newest first, without the open project and without folders that are no longer registered.

Unprotected: the real icon and menu. No test calls `Tray::new` or `Tray::refresh`, so the diffing of rows, the tooltip update, the icon resource, the handlers (including that `on_touch` runs before the menu) and the `keep_open` call are checked only by running the app. `tooltip` has no direct test here.

## Gotchas

- The menu must keep the same rows in the same order. `refresh` pairs old and new rows by position, and a test holds the kinds of rows fixed. For example, with no update the version row is still there, greyed.
- Do not rebuild the menu while it may be open: a rebuilt open menu closes under the pointer.
- The callbacks run in a window procedure. They must only pass the event on, never touch GPUI.
- Only the first icon event handler set in a process is kept, and a later menu handler replaces the earlier one. The app has exactly one tray icon.
- The icon is built with the fixed name `CodeLore` as its tooltip, and the real tooltip is set right after. Windows keeps the first tooltip as the icon's name, for its list of tray icons and for a screen reader.
- `keep_open` is called because, after the menu was open, the icon's window has the keyboard and Alt+F4 would destroy it and remove the icon.
- Quit is the last row so a script can reach it with Up and Enter.
- A row id that is a bare number, as muda (the menu library) gives rows that have none, decodes to no command and is ignored.

## See also

- [[_index]]
- [[codelore-app]]
