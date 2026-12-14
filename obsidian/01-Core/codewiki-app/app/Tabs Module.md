---
tags: [core, codewiki-app, module]
---

# Tabs Module

> Module `codewiki_app::app::tabs` defining 2 items, including `zone_label` and `page_title`.

## What it does

This file keeps the app's pages and tabs. It sets which page is shown, remembers back history, switches between tabs, and draws the tab strip under the toolbar. It also logs once per page that the page was drawn with its data, which tests and scripts read as a ready signal.

## Source

- `crates/codewiki-app/src/app/tabs.rs` — module `codewiki_app::app::tabs`

## How it works

The active tab's page and history live in the view itself. `stash_tab` copies them into the tab, and `load_tab` copies the next tab's page back and calls `show_page`. `activate_tab` and `push_tab` both stash first and refuse when `can_leave` says an edit is unsaved. `close_tabs` asks `tab_ops::plan` what remains. Closing every tab leaves one, on the wiki map.

`set_page` swaps the page, and when asked pushes the old one on a history capped at 50, skipping message and notice pages. `show_page` then resets what belongs to the page: the error, the outline glide, the details scroll, the open diagram, a new fence nonce, Home's search, and the open menu. It opens the note's folder in the sidebar, then calls `prepare_page`.

`announce_page` logs when the page is drawn with its data. It waits while work is running or a start argument is still pending.

`page_title` names a tab. `zone_label` drops a leading two-digit number from a folder name, so `01-Core` reads as `Core`.

## Items

- `pub(crate) fn page_title(page: &Page) -> String` — short name for a tab.
- `pub(crate) fn zone_label(zone: &str) -> String` — `01-Core` -> `Core`.

## Depends on

- [[codewiki-app]] — uses `Page`, `WIKI_MAP`

## Used by

- [[codewiki-app]] — from `palette_matches`, `sidebar_list`, `tab_bar`

## Tested by

No test file reaches this code within three steps.

## Gotchas

- Every `set_page` bumps `page_serial`, which keys the page-in animation and scroll state. A call that changes the page without going through `show_page` leaves stale state.
- The fence nonce changes on each `show_page`. Anything holding the old one will see the app's fences as plain code.
- `tab_page` must be used for any tab but the active one, because the active page is in the view, not in the tab.
- The tab strip's close buttons show only when more than one tab exists.
- No test file reaches this code.

## See also

- [[_index]]
- [[codewiki-app]]
