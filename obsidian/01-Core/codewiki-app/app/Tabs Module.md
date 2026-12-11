---
tags: [core, codewiki-app, module]
---

# Tabs Module

> Module `codewiki_app::app::tabs` defining 2 items, including `zone_label` and `page_title`.

## Source

- `crates/codewiki-app/src/app/tabs.rs` — module `codewiki_app::app::tabs`

## How it works

1. `AppView::tab_bar` in [[codewiki-app]] calls `page_title`.
2. `AppView::palette_matches` and `AppView::sidebar_list` in [[codewiki-app]] call `zone_label`.

## Items

- `pub(crate) fn page_title(page: &Page) -> String` — short name for a tab.
- `pub(crate) fn zone_label(zone: &str) -> String` — `01-Core` -> `Core`.

## Depends on

- [[codewiki-app]] — uses `Page`, `WIKI_MAP`

## Used by

- [[codewiki-app]] — from `palette_matches`, `sidebar_list`, `tab_bar`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
