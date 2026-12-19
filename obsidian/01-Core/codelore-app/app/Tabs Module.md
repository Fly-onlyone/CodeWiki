---
tags: [core, codelore-app, module]
---

# Tabs Module

> Module `codelore_app::app::tabs` defining 2 items, including `zone_label` and `page_title`.

## What it does

This file keeps the app's pages and tabs. It sets which page is shown, remembers back history, switches between tabs, and draws the tab strip under the toolbar. It also logs once per page that the page was drawn with its data, which tests and scripts read as a ready signal.

## Source

- `crates/codelore-app/src/app/tabs.rs` — module `codelore_app::app::tabs`

## How it works

The active tab's page and history live in the view itself. `stash_tab` copies them into the tab, and `load_tab` copies the next tab's page back and calls `show_page`. `activate_tab` and `push_tab` both stash first and refuse when `can_leave` says an edit is unsaved. `new_tab` does nothing when tabs are turned off in the settings, and a tab opened before any page loaded shows Home. `close_tabs` asks `tab_ops::plan` what remains. Closing every tab leaves one, on the wiki map.

`next_tab` (Ctrl+Tab) and `prev_tab` (Ctrl+Shift+Tab) ask `tab_ops::step` for the neighbour, going round at the ends, and pass it to `activate_tab`. So they obey the same unsaved-edit check as a click on a tab.

`set_page` swaps the page, and when asked pushes the old one on a history capped at 50, skipping message and notice pages. `show_page` then resets what belongs to the page: the error, the outline glide, the details scroll, the open diagram, a new fence nonce, Home's search, and the open menu. It opens the note's folder in the sidebar, then calls `prepare_page`.

`tab_bar` draws the strip. Each tab has a `key` that stays with it when others close, so focus and hover do not move to a neighbour. A click selects, a secondary click opens the tab's menu, and the close button has `tab_stop(false)`, since the strip is one tab stop. A plus button opens a new tab.

`announce_page` logs when the page is drawn with its data. It waits while work is running or a start argument is still pending.

`page_title` names a tab. A note's tab shows its file name without `.md`, passed through `note_label` of `main.rs`, so `_index` reads "Overview" and `_HOME` reads "Wiki map", as the sidebar and links do. `zone_label` drops a leading two-digit number from a folder name, so `01-Core` reads as `Core`.

## Items

- `pub(crate) fn page_title(page: &Page) -> String` — short name for a tab.
- `pub(crate) fn zone_label(zone: &str) -> String` — `01-Core` -> `Core`.

## Depends on

- [[codelore-app]] — uses `Page`, `note_label`

## Used by

- [[codelore-app]] — from `palette_matches`, `sidebar_list`, `tab_bar`

## Tested by

No test file reaches this code within three steps.

## Gotchas

- Every `set_page` bumps `page_serial`, which keys the page-in animation and scroll state. A call that changes the page without going through `show_page` leaves stale state.
- The fence nonce changes on each `show_page`. Anything holding the old one will see the app's fences as plain code.
- `tab_page` must be used for any tab but the active one, because the active page is in the view, not in the tab.
- The tab strip's close buttons show only when more than one tab exists.
- Tabs are found by their `key`, not by their place, in the tab bar: a new tab takes the next key, and a key is never reused in a run.
- A message or notice page is never pushed on the back history, and its tab is titled `CodeLore`.
- No test file reaches this code.

## See also

- [[_index]]
- [[codelore-app]]
