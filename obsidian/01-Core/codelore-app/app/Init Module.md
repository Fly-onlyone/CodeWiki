---
tags: [core, codelore-app, module]
---

# Init Module

> Module `codelore_app::app::init` defining 1 items, including `Parts`.

## What it does

This file builds the app's view, `AppView`, when the window opens. It creates the text inputs (toolbar search, Home search, sidebar filter, find in note, command palette), the focus handles of the menus, the saved state of the panes and settings, and the subscriptions that connect them to the view. It then fills in every field of `AppView` with its starting value.

## Source

- `crates/codelore-app/src/app/init.rs` — module `codelore_app::app::init`

## How it works

`AppView::new` calls `parts`, which makes everything that needs the window and a context, and returns it as `Parts` together with the settings' subscriptions. `parts` keeps the order the view always made them in. It also makes the page view for generated pages and gives it the app's `shortcuts`, so a focused input or button there still reaches the app's key handlers. `search_inputs` makes the toolbar search and Home's search, their subscriptions, and the slot through which Home's page passes its keys back.

`assemble` then builds the view from the parts, one field at a time. The view starts as a message page with one tab, no backend, an empty note list and "Connecting" as its busy label. The panes open or closed as `panes::load` found them. Two counters start empty: `rev_seen`, the `notes_rev` the status poll last acted on, and `list_rev`, the `notes_rev` the note list was read at.

After assembly, `new` adds the settings' subscriptions and those of `watch_idle`, which tells `efficiency` whether the window is visible and active. When the app wakes from idle, it calls `take_notes_rev`, so the note list and the waiting notes catch up. Then `new` starts the work in order: `connect`, `start_updates`, `start_tray`, `start_status_poll` and `listen` for events.

The status poll in `tray_status.rs` runs as long as the app does. Each round it asks the backend for its status and gives the answer to `take_status`, which tells the connection supervisor whether it was answered, silent or busy; then it calls `supervise`. A busy backend is asked less often. `take_status` also passes on the proposal counts, reads the notes again when `notes_rev` moved, refreshes the tray and tells the backdrop whether a wiki is being written. `backend_answered` lets any other successful request end the busy state at once.

## Items

- `struct Parts` — what `AppView::new` makes before the view itself: the page view, the inputs, the focus of the menus, the panes as they were left, the settings' state, and the subscriptions that go with them.

## Depends on

- [[Doc View Module]] — uses `DocPage`, `SearchSlot`
- [[Settings View Module]] — uses `State`

## Used by

- [[codelore-app]] — from `assemble`, `parts`

## Tested by

No test reaches this code.

## Gotchas

- Each input's subscription is where the typed text reaches the app: Change, Enter and Blur lead to suggestions, filtering, find or the palette. A subscription dropped from `Parts` silently kills that input.
- The sidebar filter's Blur only folds the filter when the window is active, because a switch to another window is not leaving the field.
- The order inside `parts` matters; it is kept as the view always made it.
- While the app is idle, the status poll does not read the note list or the waiting notes, even when `notes_rev` moved. `watch_idle` reads them once the app wakes.
- Without a tray icon (no window handle, or Windows refused) closing the window ends the app. If Windows refused the icon and the app was started for the tray, it shows the window at once instead of running unseen.
- While an update installs, the status poll loop keeps running but asks the backend nothing, because the update stops it.
- No test reaches this code, since it needs a live GPUI window.

## See also

- [[_index]]
- [[codelore-app]]
