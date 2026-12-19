---
tags: [core, codelore-app, module]
---

# Connection Module

> When the app tries to reach its backend again, and how.

## What it does

The app talks to a backend process that can disappear: it may crash, hang, be updated, or run on another machine. This module decides when the app should try to reach the backend again and what each try may do. It is pure logic with no window, network or clock of its own: the app tells it what a status poll found and what time it is, and it answers whether an attempt is due. The same waiting rule also serves the retry of the embedding server on its settings page. A sequence number lets the app ignore the result of an attempt that the user has already overtaken.

## Source

- `crates/codelore-app/src/connection.rs` — module `codelore_app::connection`

## How it works

The state lives in [[Supervisor]]. After each status poll the app calls `polled` with `Answered`, `Silent`, `Busy` or `NotAsked`. `SILENT_POLLS` (2) silent polls in a row make the backend lost, and the supervisor records a `Loss` with a due time.

`Busy` means the backend's process runs and its port is open but it did not answer in time. Such a backend is kept, not lost. `poll_pause` stretches the pause between polls (5 seconds, doubling to 30) while it stays busy. A local backend that is busy for `HANG_LIMIT` (three minutes) counts as hung and is lost, with an attempt of the kind `Replace`. A remote one is never replaced.

The app asks `due`. It returns an `Attempt` and the current sequence number when the wait is over. The first attempt of a loss on this machine is `Full`, which may start a backend, or `Replace` after a hang. Later ones are `ProbeOnly`, which only look for one that answers. A named remote backend is never started.

The attempt runs in its own task. Its result comes back through `failed`, which schedules the next try after `Backoff` (5 seconds, doubling to 30), or through `succeeded`, which clears the loss and says what was lost.

`Sequence` guards against old results. `restart` (the user switched backends or pressed "Try again") and `retry_now` bump the number, and a result with an older number is dropped.

Separately, `embed_step` and `embed_came_up` decide about the embedding server: retry only on its settings page, with a local backend, while the window is on screen and the last answer was "not reachable". A minimized window waits one second and looks again.

## Items

- `pub const BACKEND_FIRST: Duration` — the first wait before the backend is tried again, and the longest.
- `pub const BACKEND_CAP: Duration` — public constant; used by `Supervisor::default`.
- `pub const SILENT_POLLS: u32` — status polls in a row that must go unanswered before the backend counts as lost. One alone can fail on a busy machine.
- `pub const HANG_LIMIT: Duration` — how long a backend on this machine may stay busy (its process alive, its port open, no answer) before it counts as hung and is replaced. On a starved machine backends stayed silent for minutes and answered within 116 ms once the load was gone; replacing one then only adds a start to the load, and two backends on one data directory were the result. Three minutes is beyond a scan, an embedding batch or a virus scan of the program, and beyond the half minute a start may take.
- `pub const EMBED_FIRST: Duration` — the first wait before the embedding server is asked again, and the longest.
- `pub const EMBED_CAP: Duration` — public constant; used by `State::new`.
- `pub const EMBED_IDLE: Duration` — how long to wait before looking again while the window is minimized.
- `pub enum EmbedStep` — what the retry of the embedding server does next.
- `embed_step` — whether to ask the embedding server again. It is retried only on its settings page, with a backend on this machine, while the window is on screen and the last answer said the server is not reachable.
- `pub fn embed_came_up(before: Option<(&str, bool)>, after: (&str, bool)) -> bool` — whether an answer says the server came up: it was not reachable and now is, for the same provider.
- `pub struct Backoff` — waits that double from a first one up to a cap.
- `pub struct Sequence` — numbers the attempts. An attempt takes the number current when it starts; its result counts only while that number is still current, so a bump drops every result of the attempts made before it.
- `pub enum Attempt` — what an attempt may do.
- `pub enum Lost` — when the backend was lost.
- `pub enum Poll` — what a status poll of the backend in use found.
- `struct Loss` — A backend that is lost, and the attempts to reach one again.
- [[Supervisor]] — watches the backend and decides when, and how, to try it again.

## Used by

- [[Supervisor]] — from `Supervisor`, `default`, `due`, `failed`
- [[codelore-app]] — from `embed_step`, `load_embed_models`, `probe_embed_models`, `refresh_embed_models`
- [[Settings View Module]] — from `State`, `new`
- [[Repos Module (app)]] — from `reach`
- [[Doc View Module]] — from `show`

## Tested by

20 tests inline in `crates/codelore-app/src/connection.rs`.

```sh
cargo test -p codelore-app connection::
```

## What the tests protect

The tests are unit tests inside `crates/codelore-app/src/connection.rs`. They pass `Instant` values by hand, so they never wait.

They hold these promises:

- The waits double from a first value up to a cap, for the backend and for the embedding server, and `reset` starts again. A first wait above the cap becomes the cap.
- `embed_step` retries only when all conditions hold, and a hidden window waits instead of asking. `embed_came_up` is true only for a change from not reachable to reachable for the same provider.
- The backend counts as lost after two silent polls in a row. An answer or a poll not made resets the count, and a loss already open starts no second one.
- A lost local backend gets one `Full` attempt at once and then only `ProbeOnly` attempts. A lost remote backend never gets a `Full` one.
- A busy backend is not lost: its polls back off and no attempt is made. After the hang limit a local one is replaced once, then only looked for. A busy one whose process ended is started again after silent polls. A busy remote one is never replaced.
- Only one attempt runs at a time, and the offline page looks after each wait.
- `restart` and `retry_now` drop the results of earlier attempts, and the waits start again from the first.
- `lose` marks a backend as lost without a poll, and on a loss under way it lets a local backend be started again.
- An answered poll during a loss makes the next attempt due now.

What they leave unprotected: the code in the app that runs the attempts and calls these functions. A wrong call order there passes every test here. `Supervisor::succeeded` on a result with no loss open is not tried.

## Gotchas

- Nothing here uses GPUI, the clock or the network directly. Callers pass `Instant` values in, so tests need no waiting.
- A late result of an overtaken attempt must be checked with `is_current` before use. `failed` returns false and `succeeded` returns `None` for such results.
- A poll that answers while a loss is open makes the attempt due now. This covers a remote backend that comes back at the same address and token.
- `lose` is for a backend that is gone without a poll saying so, as after a failed update. On a loss already open it only lets the next attempt start a local backend again.
- `retry_now` returns false for the offline page after startup. That page's "Try again" is a new connect through `restart`.
- `Backoff::new` caps the first wait at the cap, so a first wait above the cap is never used.
- `HANG_LIMIT` is long on purpose: on a starved machine backends stayed silent for minutes, and replacing one too early left two backends on one data folder.

## See also

- [[_index]]
- [[codelore-app]]
