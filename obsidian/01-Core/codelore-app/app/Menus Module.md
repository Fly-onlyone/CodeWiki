---
tags: [core, codelore-app, module]
---

# Menus Module

> This file holds the app's popup menus: the theme menu, the Open recent menu and the right-click menu of tabs and sidebar notes.

## What it does

This file holds the app's popup menus: the theme menu, the Open recent menu and the right-click menu of tabs and sidebar notes. It opens and closes them, moves the focus in and out, and builds each menu's rows. Two helpers are shared with other parts: `recent_menu_entries` and `theme_menu_item`.

## Source

- `crates/codelore-app/src/app/menus.rs` — module `codelore_app::app::menus`

## How it works

Each menu has an open flag (or, for the right-click menu, a stored target), a highlighted row and its own focus handle. Opening one closes the palette and the other menus. A menu closes when its focus handle loses focus (Tab, for example), and then `restore_focus` is false because the focus already went elsewhere.

`theme_menu_view` hangs the menu under the toolbar's theme button. On a page that fills the window there is no toolbar, so it hangs from the top right corner under the title bar. It splits themes into Dark and Light sections and builds each row with `theme_menu_item`. `recent_menu_view` lists projects from `recent_menu_rows`, then an Open folder row, and draws nothing on a page that fills the window. `recent_menu_entries` takes the recent paths, keeps those that are registered, drops the open project, and stops at the tray's row count.

`context_items` decides the rows for a tab or a note. For a tab they are the closing rows from [[Tab Ops Module]], then Reveal in sidebar and Copy note path when the tab shows a note. For a note they are Open in new tab (when tabs are on) and Copy note path. `run_context_command` runs one. `note_secondary` and `tab_secondary` turn a right press into the menu and a middle press into a new tab or a closed tab. `reveal_note` opens the sidebar and folder, empties a filter that may hide the note, and `follow_reveal` keeps scrolling to the row while its folder opens, for a short time that follows the motion setting.

## Items

- `recent_menu_entries` — A theme as a row of a menu: its icon in a color of its own, its name, a sample of its four colors, and a mark on the one in use. The toolbar's theme menu and the theme select of the settings list themes with it, so that a theme looks the same in both. What the toolbar's Open recent menu lists: the registered repositories of `recent`, newest first, by id and label, without the open one `current`, and at most as many as the tray's Recent menu.
- `pub(crate) fn theme_menu_item(entry: &themes::Entry, in_use: bool, cx: &App) -> MenuItem` — internal function, returns `MenuItem`; called by `AppView::settings_menu_view`, `AppView::theme_menu_view`.

## Depends on

- [[codelore-app]] — uses `Repo`, `THEME_MARK`
- [[Themes Module]] — uses `Entry`, `glyph_tint`
- [[Tray Module]] — uses `RECENT_ROWS`, `recent_label`
- [[Icons Module]] — uses `for_theme`

## Used by

- [[codelore-app]] — from `recent_menu_rows`, `settings_menu_view`, `theme_menu_view`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The app's test file checks `recent_menu_entries`, the list behind the Open recent menu. It lists only projects that are still registered, newest first, without the one that is open. Each row carries the project's id and a label with its drive. A project never opened in the app is not listed. The list is never longer than the tray's Recent menu.

The menus themselves have no check here. Opening and closing them, moving the focus in and out, the rows of the right-click menu for a tab or a note, what each row does, copying a path, the Dark and Light sections of the theme menu, and revealing a note in the sidebar could all break without this file noticing.

## Gotchas

- A right-click on a target with nothing to offer opens no menu.
- Copy path strips the Windows `\\?\` prefix so the pasted path is usable.
- Middle click closes a tab, and opens a sidebar note in a new tab only when tabs are enabled.
- Opening the theme menu closes the Open recent menu and the other way round, but `open_context_menu` closes only the theme menu and the palette. Keep that in mind when adding a menu, or two layers may fight for focus.
- The Open recent list is capped at the tray's row count so the two lists agree.
- `follow_reveal` asks for another frame itself. Without that GPUI would skip the frame and the list would show its old place.

## See also

- [[_index]]
- [[codelore-app]]
