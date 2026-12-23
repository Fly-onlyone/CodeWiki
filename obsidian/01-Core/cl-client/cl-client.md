---
tags: [core, cl-client]
---

# cl-client

> Client for the CodeLore backend: discovery, autostart and HTTP calls.

## What it does

The library every CodeLore client uses to reach the backend: the desktop app and the MCP bridge. Clients keep no index. This crate finds a running backend, starts a local one when none runs, and sends HTTP requests with the bearer token. It also holds the settings for using a backend on another machine, and the helper `encode` for query strings. [[Backend]] is the main type; [[Remote Module]] stores a saved remote backend. On Windows the crate has one small module of Win32 calls to end a hung backend's process.

## Source

- `crates/cl-client/Cargo.toml` — package manifest
- `crates/cl-client/src/lib.rs` — crate root

## How it works

The crate answers one question: which backend does this client use? The order is: `CODELORE_URL` (with `CODELORE_TOKEN`; the legacy `CODEWIKI_` names still work), then the backend saved in settings, then the one on this machine named by `backend.json`, and last a new `codelore serve` it spawns itself. A busy local backend is used, not replaced. `env_remote`, `saved_remote` and `uses_remote` report the first two, so the app knows a backend is not its own to stop.

`check_remote` tests an address and token before saving: `/v1/health` must answer, then a call to `/v1/repos` proves the token. It saves nothing. `save_remote`, `use_local` and `forget_remote` pass through to [[Remote Module]].

`health` says what an address answers: a version, refused or silent. `is_older` compares versions with semver, so `connect` can replace an older local backend left from before an update.

Starting is serialized by a process-wide lock and a lock file that keeps one backend to a data folder ([[Local Module]]). `hold_starts` lets the app block new backends during an update. If the program cannot be spawned, `start_failure` turns the error into one plain sentence and logs the system's words. A refused, reset or timed out request also gets one plain sentence.

`status` asks `GET /v1/status` with a three-second limit. `poll_status` also says whether an unanswering backend is busy or gone. `shutdown` waits only 100 ms to connect, because the app asks as it quits and GPUI waits 200 ms. `with_client` makes every request name the client.

Requests made with `get`, `put`, `post` and `delete` are noted at Debug level by `noted`: method, route and status. `route` drops the query string first, so a search text never reaches the log. `decide_proposals` approves or rejects several proposals in one request, and `review_proposal` carries a reviewing agent's decision.

## Items

Modules:

- [[Local Module]] — the backend on this machine: whether it runs, starting one, and stopping one that hung or was replaced.
- [[Remote Module]] — A backend on another machine, or in Docker, that the user chose in the app instead of naming it with `CODELORE_URL`.
- [[Win32 Module (cl-client)]] — the Win32 calls of the client, its only `unsafe` code: ending the process of a backend that hung and that no running program started (`crate::local`).

Defined at the crate root:

- `pub(crate) const STARTUP_TIMEOUT: Duration` — how long a backend started here may take to answer. It answers in under a second on a warm machine; a cold disk or a virus scan of a new program can take much longer.
- `pub enum Origin` — how a client came to the backend it uses.
- [[Backend]] — struct
- `pub struct Unanswered` — A status poll that the backend did not answer.
- `pub fn env_remote() -> Option<String>` — the address `CODELORE_URL` names, when it is set. It wins over a saved backend.
- `pub fn uses_remote() -> bool` — whether clients use a backend in Docker or on another machine, named by `CODELORE_URL` or saved in the app's settings, rather than one on this machine. Such a backend is not this user's to stop.
- `pub fn saved_remote() -> Option<Remote>` — the backend saved in the app's settings, without its token.
- `pub fn named_url() -> Option<String>` — the address of the backend that is named, by `CODELORE_URL` or else by the app's settings when they use it, read without a network call. `None` when the backend on this machine is the one to use.
- `pub fn is_loopback_url(url: &str) -> bool` — whether `url` names this machine by a loopback host: `localhost`, an address in `127.0.0.0/8`, or `[::1]`. Nothing is looked up.
- `pub fn check_remote(url: &str, token: Option<&str>) -> Result<String, String>` — check that a CodeLore backend answers at `url` and accepts `token`, and return its version. `token: None` checks with the saved token. Nothing is saved.
- `pub fn save_remote(url: &str, token: Option<&str>) -> Result<(), String>` — save a backend's address and token and make every client on this machine use it: the app and an agent's MCP bridge alike. `token: None` keeps the token saved for the same address. Check it with `check_remote` first.
- `pub fn use_local() -> Result<(), String>` — go back to the backend on this machine. The saved address and token are kept for the next time.
- `pub fn forget_remote() -> Result<(), String>` — forget the saved backend and its token.
- `pub fn encode(value: &str) -> String` — Percent-encode a query-string value.
- `pub(crate) enum Health` — what `/v1/health` at an address says.
- `pub(crate) fn health(url: &str) -> Health` — internal function, returns `Health`; called by `Backend::probe_in`, `health_version`.
- `pub(crate) const STOP_TIMEOUT: Duration` — how long an old backend may take to stop after it is asked to: it first finishes the requests it is running.
- `pub(crate) fn start_failure(binary: &Path, error: &std::io::Error) -> String` — what the user is told when the backend program could not be started. The operating system's own words (`program not found`, a code) stay in the log: a banner that quotes them says nothing a person can act on.
- `pub(crate) fn codelore_binary() -> PathBuf` — the `codelore` binary: beside this executable when installed together, otherwise whatever `PATH` provides.
- `pub struct DecideResult` — what the backend did with one proposal of a batch.

And 16 more items.

## Depends on

- [[Backend]] — uses `answers`, `ask_shutdown`, `connect`, `decide_proposals`
- [[Local Module]] — uses `ASK_TIMEOUT`, `Presence`, `Probe`, `Process`
- [[Remote Module]] — uses `Remote`, `forget_in`, `normalized`, `save_in`
- [[Starts]] — uses `Starts`, `child_alive`, `end_child`, `notice_published`
- [[cl-core]] — uses `CLIENT_HEADER`, `MCP_CLIENT`, `VERSION`
- [[Logs Module]] — uses `current_level`, `init`, `path`
- [[Backend Lock Module]] — uses `held`, `holder`
- [[Env Module]] — uses `var_with`

## Used by

- [[Local Module]] — from `a_backend_still_starting_holds_up_a_start_however_long_it_takes`, `a_backend_that_ends_unanswered_while_waited_for_is_replaced_once`, `a_backend_that_finds_the_lock_held_hands_over_to_the_holder`, `a_backend_that_listened_and_is_silent_now_is_waited_for_until_it_ends`
- [[Backend]] — from `Backend`, `answers`, `ask_shutdown`, `busy_after`
- [[codelore-app]] — from `backend_to_stop`, `connect`, `connect_remote`, `install_update`
- [[codelore-mcp]] — from `decide_proposal`, `get_architecture`, `get_blast_radius`, `get_context`
- [[Review Module]] — from `a_decided_retire_proposal_is_told_in_its_own_words`, `an_approval_names_the_notes_it_wrote`, `decided_notices`, `failed`
- [[Tool Use Module]] — from `backend_skipped`, `backend_worker`
- [[Settings Pages Module]] — from `Fixture`, `Model`
- [[Markdown Module]] — from `encode`

## Tested by

4 tests inline in the crate's source files, and 39 in test files beside them.

- [[Tests of cl-client]]

```sh
cargo test -p cl-client
```

## What the tests protect

The crate's tests are in `crates/cl-client/src/tests.rs`, `crates/cl-client/src/local/tests.rs`, the remote and Win32 modules, plus one end to end test in its own program (see [[Tests of cl-client]]). They use fake backends on local sockets, stand-in processes and temporary data folders, so they need no real backend. Together they hold these promises:

- Which backend a client uses: the environment first, under the `CODELORE_` names with the legacy `CODEWIKI_` names as a fallback, then the saved backend, then the local one named by `backend.json`. A named backend that fails is never replaced by a local one, and `find` starts nothing.
- No second backend starts beside a live or busy one, and a hung one is stopped before another starts.
- `stop` waits for the backend to go, and a dead backend fails at once. A quit asks the backends it started and ends those that do not agree.
- Only a process of the named program is ended by its id.
- A check finds a dead address and a wrong token. Query values are encoded. Loopback hosts are told from look-alikes by text alone. Batch decisions keep their order, and an old backend without the decide or review route says so.
- A missing backend program and a backend that does not answer are told in plain words.
- A request leaves no token, query or body in the log at any level.

What they leave unprotected: spawning the real `codelore serve`, the missing console window on Windows, request timeouts, and the public functions `save_remote`, `use_local` and `forget_remote`. Several tests run on Windows only.

## Gotchas

- The spawned backend's output is discarded. Its own `backend.log` has the reports. A pipe nobody reads would fill and stall it.
- A start failure shows the user only the file name of the program. The operating system's wording and the full path are in the log (Warn), not in the banner.
- A newer backend is never stopped by an older client.
- An unparsable version counts as not older, so that backend is kept.
- The backend child is started with no console window on Windows, at normal priority, even when the app itself runs at idle priority.
- `check_remote` needs a token: passed in, or saved for the same address.
- `is_loopback_url` only reads the address text; it looks nothing up, so a name that points to this machine but is not `localhost` does not count as loopback.
- Error answers are not turned into transport errors. The agent is built with `http_status_as_error(false)` so the JSON message reaches the caller.
- `shutdown` gives up connecting after 100 ms. A refused connection must not hold the app's quit.
- `health` gives a loopback address one second to connect. A timeout there counts as refused, so a backend on this machine is not called silent just because Windows is slow to refuse.
- Log only what `noted` logs. `cl_core::logs` drops every Debug and Trace line of other crates, because the HTTP client's own lines hold the full address and the token.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
