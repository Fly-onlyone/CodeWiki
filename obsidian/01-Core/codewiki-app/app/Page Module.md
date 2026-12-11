---
tags: [core, codewiki-app, module]
---

# Page Module

> Module `codewiki_app::app::page` defining 1 items, including `reading_measure`.

## Source

- `crates/codewiki-app/src/app/page.rs` — module `codewiki_app::app::page`

## How it works

1. `AppView::page_content` and `AppView::reading_side` in [[codewiki-app]] call `reading_measure`.

## Items

- `pub(crate) fn reading_measure(page: &Page) -> f32` — the widest a line of `page` runs.

## Depends on

- [[Reading Module]] — uses `NOTE_MEASURE`, `WIDE_MEASURE`
- [[codewiki-app]] — uses `Page`

## Used by

- [[codewiki-app]] — from `page_content`, `reading_side`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
