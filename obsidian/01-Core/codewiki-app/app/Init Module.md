---
tags: [core, codewiki-app, module]
---

# Init Module

> Module `codewiki_app::app::init` defining 1 items, including `Parts`.

## What it does

This file builds the app's view, `AppView`, when the window opens. It creates the text inputs (toolbar search, Home search, sidebar filter, find in note, command palette), the focus handles of the menus, the saved state of the panes and settings, and the subscriptions that connect them to the view. It then fills in every field of `AppView` with its starting value.

## Source

- `crates/codewiki-app/src/app/init.rs` — module `codewiki_app::app::init`

## How it works

`AppView::new` calls `parts`, which makes everything that needs the window and a context, and returns it as `Parts` together with the settings' subscriptions. `parts` keeps the order the view always made them in. It also makes the page view for generated pages and gives it the app's `shortcuts`, so a focused input or button on that page still reaches the app's key handlers. `search_inputs` makes the toolbar search and Home's search with their subscriptions and the slot through which Home's page passes its keys back.

`assemble` then builds the view from the parts, one field at a time. The view starts as a message page with one tab, no backend, an empty note list and "Connecting" as its busy label. The panes open or closed as `panes::load` found them. Two counters of the notes start empty: `rev_seen`, the `notes_rev` the status poll last acted on, and `list_rev`, the `notes_rev` the note list was read at. With `rev_seen` empty, the first status poll that carries a `notes_rev` reads the note list and the waiting notes.

After assembly, `new` adds the settings' subscriptions and those of `watch_idle`, which tells `efficiency` whether the window is visible and active. When the app wakes from idle, `watch_idle` calls `take_notes_rev`, so the note list and the waiting notes catch up on what changed meanwhile. Then `new` starts the work in order: `connect` for the backend, `start_updates`, `start_tray`, `start_status_poll`, and `listen` for events. The status poll, in `tray_status.rs`, is what later compares `notes_rev` with `rev_seen`.

## Items

- `struct Parts` — what `AppView::new` makes before the view itself: the page view, the inputs, the focus of the menus, the panes as they were left, the settings' state, and the subscriptions that go with them.

## Depends on

- [[Doc View Module]] — uses `DocPage`, `SearchSlot`
- [[Settings View Module]] — uses `State`

## Used by

- [[codewiki-app]] — from `assemble`, `parts`

## Tested by

No test reaches this code.

## Gotchas

- Each input's subscription is where the typed text reaches the app: Change, Enter and Blur lead to suggestions, filtering, find or the palette. A subscription dropped from `Parts` silently kills that input.
- The sidebar filter's Blur only folds the filter when the window is active, because a switch to another window is not leaving the field.
- The order inside `parts` matters; it is kept as the view always made it.
- While the app is idle, the status poll does not read the note list or the waiting notes, even when `notes_rev` moved. `watch_idle` reads them once the app wakes.
- No test reaches this code, since it needs a live GPUI window.

## See also

- [[_index]]
- [[codewiki-app]]
