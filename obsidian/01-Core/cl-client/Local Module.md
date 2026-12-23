---
tags: [core, cl-client, module]
---

# Local Module

> The backend on this machine: whether it runs, starting one, and stopping one that hung or was replaced.

## What it does

This module lets a client (the desktop app, the MCP bridge, the CLI) find, start, stop and replace the CodeLore backend on the same machine. One rule runs through all of it: never run two backends for one data folder.

A backend is "gone" only when nothing listens on its port or its process has ended. A backend whose process lives but that answers slowly is "busy", as on a starved machine, and is kept. The process is known by the `Child` this program kept when it started it, or by the lock the backend holds in the data folder. A refused connection does not mean gone while the process still holds the lock, because a backend that is starting may refuse.

## Source

- `crates/cl-client/src/local.rs` — module `cl_client::local`

## How it works

`Backend::presence` calls `probe_in`, which asks `/v1/health`. An answer gives the version. A refusal or silence is judged by `alive_in`: first the kept `Child` of this program, else the lock of the data folder, where `backend.json` must not name another process.

`connect_local` uses a backend that answers (replacing it when it is older than this program) or is busy, and only otherwise calls `start_in`. `start_in` loops until its timeout. When a backend answers, it returns it. Otherwise `Starts::step` decides: wait if this process is already starting one, if one of its children still runs, or if another process holds the lock; report failure if the backend this call started ended for another reason than a held lock; or claim a start. `claim` deletes the stale `backend.json` and marks a start under way, and `spawn_claimed` then starts the program outside the shared lock and keeps its child. A backend that finds the lock held exits with a special status, and the holder is waited for.

`serve_command` builds `codelore serve` with no console window, normal priority, no inherited pipes, and without the mark of a program started under the old names.

`replace` is for a hung backend: `retire_in` asks it to stop, waits, then ends it by its `Child`, or by process id only when `certain_pid` is sure: `backend.json` names it and the lock says so. `stop_started` runs at app quit.

## Items

- `pub(crate) struct Process` — A backend on this machine: the data directory it serves and, when `backend.json` named it, its process.
- `pub enum Presence` — whether a backend runs, as far as a client can tell.
- `pub(crate) enum Probe` — `Presence`, with the version a backend that answers reports.
- [[Started]] — A backend this process started.
- [[Starts]] — the backends this process starts.
- `pub(crate) static STARTS: Mutex<Starts>` — internal static; used by `Backend::busy_after`, `Backend::connect`, `Backend::presence`, `Backend::replace` and 4 more.
- `fn backend_file(data_dir: &Path) -> Option<Value>` — `backend.json` in `data_dir`, as JSON.
- `pub(crate) fn published_pid(data_dir: &Path) -> Option<u32>` — the process that `backend.json` in `data_dir` names, if it names one.
- `pub(crate) fn starts() -> MutexGuard<'static, Starts>` — internal function, returns `MutexGuard<'static, Starts>`; called by `Backend::alive_in`, `Backend::connect_local`, `Backend::probe_in`, `Backend::replace_in` and 8 more.
- `pub(crate) fn lock(starts: &Mutex<Starts>) -> MutexGuard<'_, Starts>` — internal function, returns `MutexGuard<'_, Starts>`; called by `Backend::alive_in`, `Backend::retire_in`, `Backend::start_in`, `Backend::started_in` and 3 more.
- `pub fn hold_starts(held: bool)` — keep this process from starting a backend, or let it again. The app holds starts while an update replaces the programs: a backend started then would run the program being replaced.
- `fn found_lock_held(status: ExitStatus) -> bool` — whether a backend ended because another one holds the lock of its data directory: it is no failure, the holder is the one to use.
- `spawn_claimed` — make the start that `Starts::claim` took on, keep its child and return its process.
- `pub(crate) fn spawn_backend(data_dir: &Path) -> Result<Child, String>` — start `codelore serve` in the background.
- `pub(crate) fn serve_command(binary: &Path, data_dir: &Path) -> Command` — the command that starts `binary serve` for `data_dir` (`spawn_backend`).
- `pub fn stop_on_quit(in_use: Option<&Backend>, budget: Duration)` — stop the backends as the app quits, within `budget` in all, for GPUI gives the quit 200 ms: every backend this process started (`stop_started_within`), and `in_use` when this process did not start it. That one is only asked, for another program started it and may still use it.
- `pub(crate) fn stop_on_quit_in(starts: &Mutex<Starts>, in_use: Option<&Backend>, budget: Duration)` — internal function; called by `stop_on_quit`.
- `pub fn stop_started_within(budget: Duration)` — stop every backend this process started that still runs, within `budget`, as the app quits. One that listened is asked with its token and, once it said yes, finishes its running requests and exits by itself. One that does not say yes in time (suspended, hung) or never listened is ended, without waiting for its process: a suspended process can still be terminated, and nobody else uses a backend this process started.
- `pub(crate) fn stop_started_in(starts: &Mutex<Starts>, budget: Duration)` — internal function; called by `stop_on_quit_in`, `stop_started_within`.
- `fn end_backend_process(pid: u32) -> bool` — end the process `pid` of a backend that hung: `codelore.exe` alone.

And 5 more items.

## Depends on

- [[cl-client]] — uses `BACKEND_FILE`, `certain_pid`, `codelore_binary`, `connect_local`
- [[Backend]] — uses `Backend`, `answers`, `is_remote`, `new`
- [[Backend Lock Module]] — uses `HELD_EXIT`, `PID_FILE`, `acquire`
- [[Logs Module]] — uses `LOG_DIR_ENV`, `dir`
- [[Started]] — uses `new`, `runs`
- [[Starts]] — uses `Starts`, `child_alive`
- [[Win32 Module (cl-client)]] — uses `end_process_of`
- [[Env Module]] — uses `LEGACY_ENV`

## Used by

- [[cl-client]] — from `alive_in`, `ask_to_stop`, `certain_pid`, `connect_local`
- [[Backend]] — from `Backend`, `busy_after`, `connect`
- [[codelore-app]] — from `install_update`, `open_main_window`
- [[Starts]] — from `notice_published`, `step`

## Tested by

20 tests inline in `crates/cl-client/src/local.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cl-client --lib local::tests::
cargo test -p codelore --test plugins
```

## What the tests protect

The tests in `crates/cl-client/src/local/tests.rs` promise that a client never starts a backend beside a live one. A start waits for a backend this program is starting, however slow. A held lock means adopt, not start, even when the port refuses. A silent backend counts as busy while its process or lock lives and as gone after. Two starts waiting for a dying backend replace it once. No backend starts while starts are held (an update). A hung backend is asked to stop with its token first. One this program started is ended by its `Child`. One left by another program is ended only when its process id is certain, and otherwise the replacement is refused. A backend never inherits the old-name mark.

The quit path is held in two ways. Tests of who is asked and who is ended use a roomy budget of a second, so a loaded machine cannot drop the request: a backend that listened is asked with its token and left to finish, one that never listened or never answers is ended, and one another program started is only asked. The tests of time allow a large lateness for a loaded machine, but never the two seconds of waiting for the backend's whole answer.

Many of these tests run on Windows only and use `ping` or `cmd` as a stand-in process. They do not test the real backend or the real start of the program. The plugin tests listed with this note do not exercise this code.

## Gotchas

- Many waits are 150 ms sleeps in a loop; a start can take as long as its timeout.
- `spawning` makes other callers wait while a program starts outside the lock, because a virus scan can be slow and the app holds starts from its interface thread.
- A process id alone can be reused by another program; ending a process needs `certain_pid`, and on other platforms `end_backend_process` ends nothing.
- Without the console flags, the backend started by the console-less app gets a visible terminal and waits for it. Keep them.
- The `STARTS` lock recovers from poisoning instead of panicking.
- Quit gets 200 ms from GPUI, and the ask to a backend another program started is capped at 120 ms. On a loaded machine that ask can be dropped, so the app may leave such a backend running.
- The quit tests need slack: a test of the time allows 1.35 seconds of lateness, a test of who is asked uses a budget of a second, and a test waits up to 15 seconds for an ended process to be gone. Do not tighten them.

## See also

- [[_index]]
- [[cl-client]]
