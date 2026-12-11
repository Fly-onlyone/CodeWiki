---
tags: [core, codewiki-app, module]
---

# Menus Module

> Module `codewiki_app::app::menus` defining 2 items, including `recent_menu_entries` and `theme_menu_item`.

## Source

- `crates/codewiki-app/src/app/menus.rs` — module `codewiki_app::app::menus`

## How it works

1. `AppView::recent_menu_rows` in [[codewiki-app]] calls `recent_menu_entries`. `recent_menu_entries` calls `recent_label` in [[Tray Module]].
2. `AppView::theme_menu_view` and `AppView::settings_menu_view` in [[codewiki-app]] call `theme_menu_item`. `theme_menu_item` calls `for_theme` in [[Icons Module]], then `glyph_tint` in [[Themes Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `recent_menu_entries` — A theme as a row of a menu: its icon in a color of its own, its name, a sample of its four colors, and a mark on the one in use. The toolbar's theme menu and the theme select of the settings list themes with it, so that a theme looks the same in both. What the toolbar's Open recent menu lists: the registered repositories of `recent`, newest first, by id and label, without the open one `current`, and at most as many as the tray's Recent menu.
- `pub(crate) fn theme_menu_item(entry: &themes::Entry, in_use: bool, cx: &App) -> MenuItem` — internal function, returns `MenuItem`; called by `AppView::settings_menu_view`, `AppView::theme_menu_view`.

## Depends on

- [[codewiki-app]] — uses `Repo`, `THEME_MARK`
- [[Themes Module]] — uses `Entry`, `glyph_tint`
- [[Tray Module]] — uses `RECENT_ROWS`, `recent_label`
- [[Icons Module]] — uses `for_theme`
- [[Row]] — uses `selected`

## Used by

- [[codewiki-app]] — from `recent_menu_rows`, `settings_menu_view`, `theme_menu_view`
- [[App Module]] — from `open_recent_lists_as_many_as_the_tray`, `open_recent_lists_registered_projects_newest_first_without_the_open_one`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
