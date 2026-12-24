---
tags: [core, codelore-app]
---

# Supervisor

> Watches the backend and decides when, and how, to try it again.

## What it does

`Supervisor` decides when the CodeLore app should try to reach its backend again after losing it, and whether the try may start a backend. It also tells a backend that is lost from one that is only busy: a backend whose process runs and whose port is open, but which does not answer in time, is kept and polled less often. It touches no window and no network: the app feeds it what each status poll found, asks if an attempt is due, runs that attempt itself, and reports the result back. That keeps the rules testable.

## Source

- `crates/codelore-app/src/connection.rs` — definition of `Supervisor`

## How it works

After each poll the app calls `polled` with a `Poll`. Two silent polls in a row (`SILENT_POLLS`) make the backend lost mid-session, and the first attempt is due at once. A local backend gets one full attempt (`Attempt::Full`, which may start a backend); every later one only looks (`Attempt::ProbeOnly`). A remote backend is only looked for, never started.

A `Busy` poll is not silence. The backend is kept, and `poll_pause` gives a wait that doubles from 5 to 30 seconds, so a starved machine is not asked every few seconds. If the backend answers some other request, such as a graph request, the app calls `answered`: the busy state ends at once and polls return to their normal pace, so the banner does not wait for a delayed poll. `answered` never ends a loss. Only a local backend that stays busy for `HANG_LIMIT` (three minutes) is lost. Its one attempt is then `Attempt::Replace`, which stops the hung backend before it starts another. A remote backend is never replaced.

`due` hands out the next attempt with its sequence number, and no other becomes due until `failed` or `succeeded` is called with that number. A failure schedules the next try after a doubling wait, 5 seconds up to 30 (`Backoff`). A success clears the loss and resets the waits.

The sequence number guards against old results. `restart` (the user switched backend or pressed Try again) bumps it, so earlier attempts are dropped when they return. `retry_now` does the same for a mid-session loss and makes the next attempt immediate. `offline` is for a failed first connect: attempts only look. `lose` covers a backend that vanished with no poll, such as after a failed update.

## Items

Declared as `pub struct Supervisor`.

Members:

- `fn default() -> Self` — public method, returns `Self`; called by `AppView::assemble`.
- `pub fn seq(&self) -> u64` — the number of an attempt that starts now, such as the user's connect.
- `pub fn is_current(&self, seq: u64) -> bool` — whether the result of attempt `seq` still counts.
- `pub fn lost(&self) -> Option<Lost>` — what is lost, while it is.
- `pub fn backend_busy(&self) -> bool` — whether the backend in use is busy: it does not answer, but runs.
- `pub fn poll_pause(&self, normal: Duration) -> Duration` — the pause before the next status poll: `normal`, or a wait that doubles while the backend is busy, so that a starved machine is not asked every few seconds.
- `pub fn answered(&mut self) -> bool` — the backend in use answered a request that is not a status poll, such as a graph request it held for a while. A busy backend is busy no more, and the next poll comes at its normal pace, so the banner does not wait for a poll that the busy back-off put off. Returns true when this ended the busy state; a lost connection stays lost, as only an attempt ends that.
- `pub fn restart(&mut self) -> u64` — the user switched backends or pressed "Try again", and a connect follows. The results of the attempts made before are dropped, and the waits start again from the first. Returns the connect's number.
- `pub fn offline(&mut self, now: Instant)` — the connect failed and the offline page shows. Look for a backend after each wait from now on; these attempts start none.
- `pub fn polled(&mut self, poll: Poll, remote: bool, now: Instant) -> bool` — take what a status poll of the backend in use found. Returns true when this poll makes the backend lost. `remote` says whether that backend was named rather than found or started on this machine; only one on this machine may be started again. A busy backend is kept and polled less often; one on this machine that stays busy for `HANG_LIMIT` is lost, to be replaced.
- `pub fn retry_now(&mut self, now: Instant) -> bool` — the user asked to reconnect while the backend in use is lost: drop the attempt under way, and make the next one now, as the first of a loss. Returns false when nothing is lost mid-session; the offline page's "Try again" is a connect of its own (`restart`).
- `pub fn lose(&mut self, remote: bool, now: Instant)` — the backend in use is gone and could not be started again, as after a failed update: lost mid-session, though no poll said so. It was just tried, so the first attempt waits. A loss under way goes on, its next attempt allowed to start a backend on this machine again: the update may have refused the one it had.
- `pub fn due(&mut self, now: Instant) -> Option<(Attempt, u64)>` — the attempt to make now, with its number, when one is due. It runs until `failed` or `succeeded` is given its number, and no other is due meanwhile.
- `pub fn until_due(&self, now: Instant) -> Option<Duration>` — how long until the next attempt is due. `None` while none waits.
- `pub fn failed(&mut self, seq: u64, now: Instant) -> bool` — attempt `seq` reached no backend: try again after the next wait. Returns false for an attempt whose result no longer counts.
- `pub fn succeeded(&mut self, seq: u64) -> Option<Lost>` — attempt `seq` reached a backend. Returns what had been lost, or `None` when the result no longer counts and the backend it found is dropped.

And 1 more private item with no comment.

## Depends on

- [[Connection Module]] — uses `Attempt`, `BACKEND_CAP`, `BACKEND_FIRST`, `Backoff`

## Used by

- [[codelore-app]] — from `AppView`, `assemble`, `switch_backend`

## Tested by

21 tests inline in `crates/codelore-app/src/connection.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/doc_view/tests.rs`

```sh
cargo test -p codelore-app connection::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app doc_view::tests::
```

## What the tests protect

The tests inside `crates/codelore-app/src/connection.rs` run `Supervisor` with made-up clock values and check each decision, with no network and no window. They hold:

- Loss: the backend is lost only after two silent polls in a row. An answer or a poll that was not made resets the count, and more silence once lost starts no new loss.
- Which attempt: a lost local backend gets one `Full` attempt at once, then only `ProbeOnly` looks after waits that double from 5 to 30 seconds. A remote backend is only ever looked for.
- Busy backends: a busy backend is not lost however often it is busy within the hang limit, makes no attempt, and is polled at doubling pauses. An answer to any request ends the busy state and restores the normal pause, but does not end a loss. A local one busy for the hang limit is lost and gets a `Replace` attempt, then only looks. One whose process ended goes silent and is started again. A remote one is never replaced.
- Timing: one attempt runs at a time, and an answered poll during a loss makes the next attempt due now.
- The offline page waits before its first look, and its looks never start a backend, also after `lose`.
- Stale results: `restart` and `retry_now` drop the results of earlier attempts.

The index also lists `crates/codelore-app/src/app/tests.rs` and `crates/codelore-app/src/doc_view/tests.rs`. Neither makes a check of the supervisor: they cover the window and the drawing of pages.

Not protected: the app's real polling, the real starting or stopping of a backend, and the screens that show the loss. The tests assume the app passes the right `remote` flag and clock.

## Gotchas

- A single silent poll never counts: a busy machine can miss one.
- Busy is not lost. On a starved machine backends stayed silent for minutes and answered once the load was gone, and replacing one then put two backends on one data directory. That is why a hang needs three minutes.
- `answered` returns true only when it ended a busy state. After a loss it returns false and the loss stays until an attempt succeeds.
- `failed` and `succeeded` ignore a result whose number is no longer current, and a found backend is dropped then.
- While a loss is open, an answered poll makes the next attempt due now. A remote backend that comes back needs no wait.
- `retry_now` returns false for a startup loss; the offline page's Try again is a new connect through `restart`.

## See also

- [[_index]]
- [[Connection Module]]
