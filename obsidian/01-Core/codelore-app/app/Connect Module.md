---
tags: [core, codelore-app, module]
---

# Connect Module

> This part of `AppView` connects the app to its backend and keeps that link working.

## What it does

This part of `AppView` connects the app to its backend and keeps that link working. It starts the first connection, shows the offline page when that fails, tries again when the backend is lost, and runs every piece of slow backend work off the UI thread. It also shows the banner above the page while the backend does not answer. `Runs` is the small record behind `AppView::run`: it knows which jobs are under way, so a late answer can never push the user off a page they chose afterwards.

## Source

- `crates/codelore-app/src/app/connect.rs` — module `codelore_app::app::connect`

## How it works

`connect` runs `reach` in a background task with the `Full` attempt. If the user chose another backend meanwhile (`is_current` is false), the result is dropped. On success `take_connection` stores the backend and the repository list, opens the folder the app was started on, else the repository opened last, else Home, and then carries out what a second launch asked for. On failure the offline page shows and `offline` tells the supervisor to keep looking.

`supervise` asks [[Supervisor]] whether an attempt is due and, if so, runs it in a task of its own, since a start may take half a minute. It returns the time until the next one. `take_attempt` takes the result. A stale result is dropped. A result that arrives while an update installs counts as failed, because the update stops the backend. A success after a startup loss goes to `take_connection`, or stays on the settings page and reloads it. A success after a mid-session loss retires the replaced backend (`retire_replaced`), clears the old errors and the silent flag, reloads the repository and shows a "Reconnected" toast.

`run` is the way to do blocking backend work. It starts a `Runs` entry, shows the label as the busy line, and spawns the work. When the result comes, `finish` says whether any page was asked for since the run began. If none was, `done` may change the page. If one was, `hold_page` is set while `done` runs, `set_page` keeps the current page, and a toast tells how the run ended. A successful result also calls `backend_answered`, which ends a busy state.

`reconnect_banner` words the line for a lost or busy backend. `reconnect` is the user's retry: `retry_now` for a loss, else a fresh `connect`.

## Items

- `pub(crate) struct Runs` — the work `AppView::run` has under way, and the pages asked for meanwhile. A backend that is held answers late and all at once: the result of an older run must not take the place of a page asked for after it.

## Used by

- [[codelore-app]] — from `AppView`, `run`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The app's test file checks `Runs`, the record behind `AppView::run`. The promise is that a late result never replaces a newer page. When two runs overlap, the newer one may show its page. The older one, which ends last, may not once another page was asked for. The busy line keeps the label of a run still under way and clears only when the last one ends. A run that stands alone shows its page, unless the user opened a page meanwhile.

The connection work itself has no check here. No test drives `connect`, `supervise`, `take_attempt` or `take_connection`. So a stale attempt that is not dropped, a result taken during an update, a replaced backend that keeps running, the reconnect banner and `reconnect` could all break unnoticed. No test covers the failure path of `run`, which either sets the error line or shows a toast, and none covers `take_read_list` or `reload_repo`.

## Gotchas

- A held backend answers late and all at once. Without `Runs`, an older result would replace a newer page. `asked` must be called whenever a page is shown, or `finish` gives the wrong answer.
- `run` does nothing while an update is installing, and nothing without a backend. The caller gets no error then.
- `hold_page` and `page_kept` are only meant for the moment `done` runs. Leaving `hold_page` set would freeze every page change.
- The busy line shows the newest run still under way, not the one that just ended.
- `reload_notes` and `reload_note_list` go through `settings_request`, not `run`, so they show no busy line and no progress, and they drop an answer for a repository that is no longer open.
- `retire_replaced` never stops a remote backend, and only asks a local one to stop; its process may run for a moment.
- `reconnect` does nothing while connected or while another connect runs.

## See also

- [[_index]]
- [[codelore-app]]
