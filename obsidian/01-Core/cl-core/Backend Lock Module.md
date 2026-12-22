---
tags: [core, cl-core, module]
---

# Backend Lock Module

> One backend for each data directory.

## What it does

This module makes sure only one `codelore serve` runs for each data folder. Two backends on one folder would both write the vaults, `repos.json` and the claims on waiting notes, each with locks of its own process. The backend takes an exclusive lock on `backend.lock` before it binds a port and holds it until it ends. A second `serve` finds the lock held and exits at once with status 3, `HELD_EXIT`, and its client uses the backend that holds it.

Clients also use the lock to learn whether a backend lives: `held` says yes, no or unknown, and `holder` says which process.

## Source

- `crates/cl-core/src/backend_lock.rs` — module `cl_core::backend_lock`

## How it works

The lock is the operating system's, taken through `File::try_lock`. It is not the file's existence, so it ends with the process that holds it, a crashed one too, and a dead backend never keeps the next one out.

`acquire` creates the folder and the file when missing, then tries the lock. While it is held by someone else it retries every 25 ms for a grace of 750 ms (`acquire_within` takes the grace as a parameter), then answers `Refused::Held`; any other error is `Refused::Failed`. On success it writes its process id to `backend.pid`.

`held` opens the file and tries the lock. A free lock is released again at once and answered as `Some(false)`; a blocked one is `Some(true)`; a missing file is `Some(false)`, and an unreadable one is `None`. `holder` answers the id in `backend.pid`, but only while the lock is held, because Windows lets no other process read a locked file.

## Items

- `pub const FILE: &str` — the lock file in the data directory.
- `pub const PID_FILE: &str` — the file beside `FILE` where the holder of the lock writes its process id.
- `pub const HELD_EXIT: u8` — the exit status of a `codelore serve` that found another backend holding the lock of its data directory. A client that started it uses that one.
- `const GRACE: Duration` — how long `acquire` tries again while the lock is held. A client that asks `held` holds the lock for an instant, and Windows frees the lock of a process that ended a moment after it ends. A backend that holds it longer than this runs.
- `pub struct Lock` — the lock of a data directory, held until it is dropped or the process ends.
- `pub enum Refused` — why `acquire` did not take the lock.
- `pub fn acquire(data_dir: &Path) -> Result<Lock, Refused>` — take the lock of `data_dir`, making the folder and the file when they are missing.
- `pub fn acquire_within(data_dir: &Path, grace: Duration) -> Result<Lock, Refused>` — `acquire`, trying again for `grace` while the lock is held.
- `pub fn held(data_dir: &Path) -> Option<bool>` — whether a backend holds the lock of `data_dir`: `Some(true)` while one runs, `Some(false)` when none does or none ever took it, `None` when it cannot be told. Asking takes the lock for an instant when it is free, which `acquire` waits out.
- `pub fn holder(data_dir: &Path) -> Option<u32>` — the process that holds the lock of `data_dir`, as it wrote in `PID_FILE`; `None` when no process holds it (`held`) or the file does not name one.

## Used by

- [[Local Module]] — from `a_backend_that_finds_the_lock_held_hands_over_to_the_holder`, `a_held_lock_means_adopting_not_starting`, `a_hung_backend_left_by_an_ended_program_is_ended_by_its_certain_process`, `a_hung_backend_this_program_did_not_start_is_not_replaced`
- [[cl-client]] — from `alive_in`, `certain_pid`
- [[codelore]] — from `a_second_serve_is_refused_while_the_first_holds_the_lock`, `hold_the_lock`
- [[Serve Module]] — from `lock`, `lock_in`
- [[codelore-mcp]] — from `a_busy_backend_is_kept`
- [[Starts]] — from `step`

## Tested by

2 tests inline in `crates/cl-core/src/backend_lock.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/serve_lock.rs`

```sh
cargo test -p cl-core --lib backend_lock::
cargo test -p codelore --test serve_lock
```

## What the tests protect

The tests inside the module promise: nobody ever took the lock means not held and no file is made; a second `acquire` is refused while the first holds it, and only after waiting its grace; asking with `held` does not take the lock from the holder; the holder names itself; a file left by a gone holder names nobody; and a lock freed within the grace is taken. The serve test of the `codelore` crate runs two real programs: a second `serve` exits with status 3, says another backend holds the lock and publishes nothing; after the holder is killed the next one goes on. Nothing tests a failure to make the folder or file, or two `acquire` calls racing at the same moment.

## Gotchas

- `held` takes the lock for an instant when it is free. A starting backend can be refused by that blink, which is why `acquire` waits out a grace period.
- Windows frees the lock of a process a moment after it ends, so a client may see a lock held for a short time after a crash.
- The process id comes from a separate file because a locked file cannot be read by another process on Windows.
- The lock file stays on disk, empty; only the lock matters.

## See also

- [[_index]]
- [[cl-core]]
