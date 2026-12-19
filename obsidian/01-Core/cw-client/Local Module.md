---
tags: [core, cw-client, module]
---

# Local Module

> The backend on this machine: whether it runs, starting one, and stopping one that hung or was replaced.

## What it does

This module lets a client (the desktop app, the MCP bridge, the CLI) find, start, stop and replace the CodeLore backend on the same machine. One rule runs through all of it: never run two backends for one data folder.

A backend is "gone" only when nothing listens on its port or its process has ended. A backend whose process lives but that answers slowly is "busy", as on a starved machine, and is kept. The process is known by the `Child` this program kept when it started it, or by the lock the backend holds in the data folder. A refused connection does not mean gone while the process still holds the lock, because a backend that is starting may refuse.

## Source

- `crates/cw-client/src/local.rs` — module `cw_client::local`

## How it works

`Backend::presence` calls `probe_in`, which asks `/v1/health`. An answer gives the version. A refusal or silence is judged by `alive_in`: first the kept `Child` of this program, else the lock of the data folder, where `backend.json` must not name another process.

`connect_local` uses a backend that answers (replacing it when it is older than this program) or is busy, and only otherwise calls `start_in`. `start_in` loops until its timeout. When a backend answers, it returns it. Otherwise `Starts::step` decides: wait if this process is already starting one, if one of its children still runs, or if another process holds the lock; report failure if the backend this call started ended for another reason than a held lock; or claim a start. `claim` deletes the stale `backend.json` and marks a start under way, and `spawn_claimed` then starts the program outside the shared lock and keeps its child. A backend that finds the lock held exits with a special status, and the holder is waited for.

`serve_command` builds `codelore serve` with no console window, normal priority, no inherited pipes, and without the mark of a program started under the old names.

`replace` is for a hung backend: `retire_in` asks it to stop, waits, then ends it by its `Child`, or by process id only when `certain_pid` is sure: `backend.json` names it and the lock says so. `stop_started` runs at app quit.

## Items

- `pub(crate) struct Process` — A backend on this machine: the data directory it serves and, when `backend.json` named it, its process.
- `pub enum Presence` — whether a backend runs, as far as a client can tell.
- `pub(crate) enum Probe` — `Presence`, with the version a backend that answers reports.
- `const ASK_CONNECT_TIMEOUT: Duration` — how long that request may take to connect: the backend is on this machine, which accepts at once while it listens.
- [[Started]] — A backend this process started.
- [[Starts]] — the backends this process starts.
- `pub(crate) static STARTS: Mutex<Starts>` — internal static; used by `Backend::busy_after`, `Backend::connect`, `Backend::presence`, `Backend::replace` and 3 more.
- `fn backend_file(data_dir: &Path) -> Option<Value>` — `backend.json` in `data_dir`, as JSON.
- `pub(crate) fn published_pid(data_dir: &Path) -> Option<u32>` — the process that `backend.json` in `data_dir` names, if it names one.
- `pub(crate) fn starts() -> MutexGuard<'static, Starts>` — internal function, returns `MutexGuard<'static, Starts>`; called by `Backend::alive_in`, `Backend::connect_local`, `Backend::probe_in`, `Backend::replace_in` and 6 more.
- `pub(crate) fn lock(starts: &Mutex<Starts>) -> MutexGuard<'_, Starts>` — internal function, returns `MutexGuard<'_, Starts>`; called by `Backend::alive_in`, `Backend::retire_in`, `Backend::start_in`, `spawn_claimed` and 2 more.
- `pub fn hold_starts(held: bool)` — keep this process from starting a backend, or let it again. The app holds starts while an update replaces the programs: a backend started then would run the program being replaced.
- `fn found_lock_held(status: ExitStatus) -> bool` — whether a backend ended because another one holds the lock of its data directory: it is no failure, the holder is the one to use.
- `spawn_claimed` — make the start that `Starts::claim` took on, keep its child and return its process.
- `const CREATE_NO_WINDOW: u32` — `CreateProcess` flags: no console window, and the normal priority.
- `pub(crate) fn spawn_backend(data_dir: &Path) -> Result<Child, String>` — start `codelore serve` in the background.
- `pub(crate) fn serve_command(binary: &Path, data_dir: &Path) -> Command` — the command that starts `binary serve` for `data_dir` (`spawn_backend`).
- `pub fn stop_started()` — ask every backend this process started that still runs to stop, as the app quits: one that listened with its token, and one that never listened is ended, since it serves nobody. Returns once each was asked; the app does not wait for them to finish.
- `pub(crate) fn stop_started_in(starts: &Mutex<Starts>)` — internal function; called by `stop_started`.
- `fn end_backend_process(pid: u32) -> bool` — end the process `pid` of a backend that hung: `codelore.exe` alone.

And 3 more items.

## Depends on

- [[cw-client]] — uses `BACKEND_FILE`, `ask_to_stop`, `certain_pid`, `codelore_binary`
- [[Backend]] — uses `Backend`, `answers`, `new`, `poll_status`
- [[Backend Lock Module]] — uses `HELD_EXIT`, `PID_FILE`, `acquire`
- [[Logs Module]] — uses `LOG_DIR_ENV`, `dir`
- [[Started]] — uses `new`, `runs`
- [[Starts]] — uses `Starts`, `child_alive`
- [[Win32 Module (cw-client)]] — uses `end_process_of`
- [[Env Module]] — uses `LEGACY_ENV`

## Used by

- [[cw-client]] — from `alive_in`, `ask_to_stop`, `certain_pid`, `connect_local`
- [[Backend]] — from `Backend`, `busy_after`, `connect`
- [[codelore-app]] — from `install_update`, `open_main_window`
- [[Starts]] — from `notice_published`, `step`

## Tested by

17 tests inline in `crates/cw-client/src/local.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cw-client --lib local::tests::
cargo test -p codelore --test plugins
```

## What the tests protect

The tests in this module promise that a client never starts a backend beside a live one. A start waits for a backend this program is starting, however slow; a held lock means adopt, not start; a silent backend counts as busy while its process or lock lives and as gone after; two starts waiting for a dying backend replace it once. No backend starts while starts are held (an update). A hung backend is stopped first, asked with its token and ended by its `Child`. One this program did not start is not replaced unless its process is certain. Quit stops every backend this program started, and a backend never inherits the old-name mark.

Most of these tests run on Windows only and use `ping` as a stand-in process. They do not test the real backend or the real start of the program. The plugin tests listed with this note do not exercise this code directly.

## Gotchas

- Many waits are 150 ms sleeps in a loop; a start can take as long as its timeout.
- `spawning` makes other callers wait while a program starts outside the lock, because a virus scan can be slow and the app holds starts from its interface thread.
- A process id alone can be reused by another program; ending a process needs `certain_pid`, and on other platforms `end_backend_process` ends nothing.
- Without the console flags, the backend started by the console-less app gets a visible terminal and waits for it. Keep them.
- The `STARTS` lock recovers from poisoning instead of panicking.

## See also

- [[_index]]
- [[cw-client]]
