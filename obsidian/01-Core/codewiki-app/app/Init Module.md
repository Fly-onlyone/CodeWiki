---
tags: [core, codewiki-app, module]
---

# Init Module

> Module `codewiki_app::app::init` defining 1 items, including `Parts`.

## Source

- `crates/codewiki-app/src/app/init.rs` — module `codewiki_app::app::init`

## Items

- `struct Parts` — what `AppView::new` makes before the view itself: the page view, the inputs, the focus of the menus, the panes as they were left, the settings' state, and the subscriptions that go with them.

## Depends on

- [[Doc View Module]] — uses `DocPage`, `SearchSlot`
- [[Settings View Module]] — uses `State`

## Used by

- [[codewiki-app]] — from `assemble`, `parts`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki-app]]
