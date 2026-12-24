---
tags: [core, codelore-app, module]
---

# Editing Module

> Module `codelore_app::app::editing` defining 1 items, including `edit_is_due`.

## Source

- `crates/codelore-app/src/app/editing.rs` — module `codelore_app::app::editing`

## How it works

1. `AppView::start_frame` in [[codelore-app]] calls `edit_is_due`.

## Items

- `pub(crate) fn edit_is_due(asked: Option<usize>, serial: usize, on_note: bool) -> bool` — whether the editor a start argument `asked` for (at that page's serial) opens on the page of `serial`: on a note, and not on the one that was open before. An editor opened there was closed again by the note that arrived.

## Used by

- [[codelore-app]] — from `start_frame`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## See also

- [[_index]]
- [[codelore-app]]
