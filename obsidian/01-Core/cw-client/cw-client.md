---
tags: [core, cw-client]
---

# cw-client

> Client for the CodeWiki backend: discovery, autostart and HTTP calls.

## What it does

The library every CodeWiki client uses to reach the backend: the desktop app and the MCP bridge. Clients keep no index. This crate finds a running backend, starts a local one when none runs, and sends HTTP requests with the bearer token. It also holds the settings for using a backend on another machine, and the helper `encode` for query strings. [[Backend]] is the main type; [[Remote Module]] stores a saved remote backend.

## Source

- `crates/cw-client/Cargo.toml` — package manifest
- `crates/cw-client/src/lib.rs` — crate root

## How it works

The crate answers one question: which backend does this client use? The order is: `CODEWIKI_URL` (with `CODEWIKI_TOKEN`), then the backend saved in settings, then the one on this machine named by `backend.json`, and last a new `codewiki serve` it spawns itself. `env_remote`, `saved_remote` and `uses_remote` report the first two, so the app knows a backend is not its own to stop.

`check_remote` tests an address and token before saving: `/v1/health` must answer, then a call to `/v1/repos` proves the token. It saves nothing. `save_remote`, `use_local` and `forget_remote` pass through to [[Remote Module]].

`health_version` reads the version from `/v1/health`. `is_older` compares versions with semver, so `connect` can replace an older local backend left from before an update.

Starting is serialized by a process-wide lock (`Starts`). It tracks the child started last, whether a start is under way, and whether starts are held. `hold_starts` lets the app block new backends during an update. `spawn_backend` runs `codewiki serve` beside this executable, or from `PATH`, with the data and log folders set in its environment. If the program cannot be spawned, `start_failure` turns the error into one plain sentence and logs the system's words.

`status` asks `GET /v1/status` with a three-second limit, since the app asks every few seconds; a 404 gives `None`, for a backend too old to have the route. `shutdown` waits only 100 ms to connect, because the app asks as it quits and GPUI waits 200 ms. `with_client` makes every request name the client, so the backend can tell the app when an agent last called.

Every request is noted by `noted` at Debug level: method, route and status. `route` drops the query string first, so a search text never reaches the log.

`decide_proposals` approves or rejects several proposals in one request, and `review_proposal` carries a reviewing agent's decision.

## Items

Modules:

- [[Remote Module]] — A backend on another machine, or in Docker, that the user chose in the app instead of naming it with `CODEWIKI_URL`.

Defined at the crate root:

- `pub enum Origin` — how a client came to the backend it uses.
- [[Backend]] — struct
- `fn agent(timeout: Duration) -> ureq::Agent` — private function, returns `ureq::Agent`; called by `Backend::new`, `Backend::status`, `health_version`.
- `fn process_env(name: &str) -> Option<String>` — private function, returns `Option<String>`; called by `Backend::connect`, `Backend::find`, `env_remote`.
- `pub fn env_remote() -> Option<String>` — the address `CODEWIKI_URL` names, when it is set. It wins over a saved backend.
- `pub fn uses_remote() -> bool` — whether clients use a backend in Docker or on another machine, named by `CODEWIKI_URL` or saved in the app's settings, rather than one on this machine. Such a backend is not this user's to stop.
- `pub fn saved_remote() -> Option<Remote>` — the backend saved in the app's settings, without its token.
- `pub fn named_url() -> Option<String>` — the address of the backend that is named, by `CODEWIKI_URL` or else by the app's settings when they use it, read without a network call. `None` when the backend on this machine is the one to use.
- `pub fn is_loopback_url(url: &str) -> bool` — whether `url` names this machine by a loopback host: `localhost`, an address in `127.0.0.0/8`, or `[::1]`. Nothing is looked up.
- `pub fn check_remote(url: &str, token: Option<&str>) -> Result<String, String>` — check that a CodeWiki backend answers at `url` and accepts `token`, and return its version. `token: None` checks with the saved token. Nothing is saved.
- `pub fn save_remote(url: &str, token: Option<&str>) -> Result<(), String>` — save a backend's address and token and make every client on this machine use it: the app and an agent's MCP bridge alike. `token: None` keeps the token saved for the same address. Check it with `check_remote` first.
- `pub fn use_local() -> Result<(), String>` — go back to the backend on this machine. The saved address and token are kept for the next time.
- `pub fn forget_remote() -> Result<(), String>` — forget the saved backend and its token.
- `pub fn encode(value: &str) -> String` — Percent-encode a query-string value.
- `fn health_version(url: &str) -> Option<String>` — the version a backend reports, when it answers `/v1/health`. A backend that answers without a version reports an empty string.
- `fn lock(starts: &Mutex<Starts>) -> MutexGuard<'_, Starts>` — private function, returns `MutexGuard<'_, Starts>`; called by `Backend::start_in`, `spawn_claimed`, `starts`.
- `pub fn hold_starts(held: bool)` — keep this process from starting a backend, or let it again. The app holds starts while an update replaces the programs: a backend started then would run the program being replaced.
- `fn request_failure(error: &ureq::Error) -> String` — what the user is told when a request to the backend failed in transport. A backend that ended or hangs is the common cause, and the operating system's words ("actively refused it", a code) say nothing a person can act on, so those cases get one plain sentence; the rest keep the error text.
- `noted` — note a request in the log at Debug: its method, its route and how it ended. Never the query string, the token or a body. The HTTP client's own lines hold all three, and the logger keeps none of them (`cw_core::logs`).
- `pub struct DecideResult` — what the backend did with one proposal of a batch.

And 23 more items.

## Depends on

- [[Backend]] — uses `answers`, `connect`, `decide_proposals`, `delete`
- [[Remote Module]] — uses `Remote`, `forget_in`, `normalized`, `save_in`
- [[Logs Module]] — uses `LOG_DIR_ENV`, `current_level`, `dir`, `flush`
- [[cw-core]] — uses `CLIENT_HEADER`, `MCP_CLIENT`
- [[Paths Module]] — uses `DATA_DIR_ENV`, `data_dir`

## Used by

- [[Backend]] — from `Backend`, `answers`, `connect`, `decide_proposals`
- [[codewiki-mcp]] — from `decide_proposal`, `get_architecture`, `get_blast_radius`, `get_context`
- [[codewiki-app]] — from `backend_to_stop`, `connect`, `connect_remote`, `install_update`
- [[Review Module]] — from `a_decided_retire_proposal_is_told_in_its_own_words`, `an_approval_names_the_notes_it_wrote`, `decided_notices`, `failed`
- [[Tool Use Module]] — from `backend_skipped`, `backend_worker`
- [[Settings Pages Module]] — from `Fixture`, `Model`
- [[Markdown Module]] — from `encode`
- [[Review View Module]] — from `decide`

## Tested by

27 tests inline in the crate's source files.

- [[Tests of cw-client]]

```sh
cargo test -p cw-client
```

## What the tests protect

The crate's tests are in `crates/cw-client/src/tests.rs` and in the remote module, plus one end to end test in its own program (see [[Tests of cw-client]]). They use fake backends on local sockets and temporary data folders, so they need no real backend. Together they hold these promises:

- Which backend a client uses: `CODEWIKI_URL` first, then the saved backend, then the local one named by `backend.json`. A named backend that fails is never replaced by a local one, and `find` starts nothing.
- Only an older local backend is replaced, and starts are serialized: they wait for a backend that is starting, replace one that ends unanswered once, and stop while starts are held.
- `stop` waits for the backend to go, and a dead backend fails at once.
- A check finds a dead address and a wrong token. Query values are encoded. `is_loopback_url` tells loopback hosts from look-alikes by text alone. Batch decisions keep their order, and an old backend without the decide or review route says so.
- A missing backend program is reported as "missing, reinstall" with the file name only; other start failures never show the folder path.
- Saved remote settings keep the token encrypted.
- A request leaves no token, query or body in the log at any level.

What they leave unprotected: spawning the real `codewiki serve`, the missing console window on Windows, request timeouts, and the pass-through functions `save_remote`, `use_local` and `forget_remote` beyond what the remote module's own tests cover. The start-rule tests and the saved-backend test are compiled on Windows only, so other platforms do not check them.

## Gotchas

- The spawned backend's output is discarded. Its own `backend.log` has the reports. A pipe nobody reads would fill and stall it.
- A start failure shows the user only the file name of the program. The operating system's wording and the full path are in the log (Warn), not in the banner.
- A newer backend is never stopped by an older client.
- An unparsable version counts as not older, so that backend is kept.
- The backend child is started with no console window on Windows, at normal priority, even when the app itself runs at idle priority.
- `check_remote` needs a token: passed in, or saved for the same address.
- `is_loopback_url` only reads the address text; it looks nothing up, so a name that points to this machine but is not `localhost` does not count as loopback.
- Error answers are not turned into transport errors. The agent is built with `http_status_as_error(false)` so the JSON message reaches the caller.
- `shutdown` gives up connecting after 100 ms. That is enough for a backend on this machine that runs, and a refused connection must not hold the app's quit.
- Log only what `noted` logs. The HTTP client's own Debug lines hold the full address, the token and the bytes sent; `cw_core::logs` drops every Debug and Trace line of other crates for that reason, and a test checks that a request leaves no token, query or body in the log.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
