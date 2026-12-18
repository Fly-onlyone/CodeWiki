---
tags: [core, cw-client]
---

# Backend

> `Backend` struct defined in `cw_client` with 30 methods.

## What it does

`Backend` is the handle a client holds to talk to the CodeWiki backend over HTTP. It knows the backend's address, its bearer token and how the client came to it (`Origin`: named by `CODEWIKI_URL`, saved in the app's settings, or local). The app and the MCP bridge in [[codewiki-mcp]] both use it, so neither keeps an index of its own.

## Source

- `crates/cw-client/src/lib.rs` — definition of `Backend`

## How it works

`connect` picks a backend in a fixed order.

1. `named` first. `CODEWIKI_URL` wins, and needs `CODEWIKI_TOKEN`. Otherwise a backend saved in settings is used when marked in use, after its token is read ([[Remote Module]]) and `/v1/health` answers.
2. Else `running_in` reads `backend.json` in the data directory and checks health. If that backend reports an older version than this program (`is_older`), `stop` replaces it. A newer or unreadable version is kept.
3. Else `start` spawns `codewiki serve` and waits up to 30 seconds for `backend.json` to name a backend that answers.

`find` is the same lookup but never starts anything and returns `Ok(None)` when nothing runs.

Starts are guarded by a process-wide `STARTS` lock. Only one start runs at a time. A second caller waits for the one started last, as long as that process runs and has never been named in `backend.json`. If it ends without answering, one new start replaces it, even when two callers wait.

Requests go through `get`, `put`, `post` and `delete`. Each adds the `Authorization` bearer header through `authorized`, and a client that called `with_client` also sends the client header. Each wraps its call in `noted`, which writes one Debug log line: method, route and status (or `failed`). `route` cuts the query string off first. An error answer becomes the backend's own `error` text, or `backend returned <status>`. `repo_id` registers a path, and when that fails on a remote backend it matches known repositories by id or folder name.

## Items

Declared as `pub struct Backend`.

Members:

- `pub fn find() -> Result<Option<Self>, String>` — find a backend that runs, and never start one: the one named by `CODEWIKI_URL` or in the app's settings, or else the one on this machine that `backend.json` names, when it answers `/v1/health`. `Ok(None)` when nothing is named and no backend runs here.
- `pub fn connect() -> Result<Self, String>` — find a backend, starting a local one if needed.
- `pub fn url(&self) -> &str` — base URL of the backend this client talks to.
- `pub fn origin(&self) -> Origin` — how this client came to its backend.
- `pub fn is_remote(&self) -> bool` — whether the backend was named, by `CODEWIKI_URL` or in the app's settings, rather than found or started on this machine. A named backend is not this client's to stop.
- `pub fn shutdown(&self) -> Result<(), String>` — ask the backend to stop once its running requests are done.
- `pub fn answers(&self) -> bool` — whether the backend still answers `/v1/health`.
- `pub fn stop(&self) -> bool` — stop the backend and wait until it no longer answers. Returns false when it could not be asked or is still running after `STOP_TIMEOUT`.
- `pub fn with_client(mut self, client: &'static str) -> Self` — the same backend, with every request saying what this client is. The MCP bridge passes `MCP_CLIENT`, so the backend can tell the app when an agent last called. The app itself sends nothing.
- `pub fn status(&self) -> Result<Option<Value>, String>` — what the backend is doing (`GET /v1/status`): the wiki updates that are running and when a bridge last called. `None` from a backend too old to have the route.
- `pub fn get(&self, path: &str) -> Result<Value, String>` — public method, returns `Result<Value, String>`; called by `Backend::get_optional`, `Backend::proposal`, `Backend::proposals`, `Backend::repo_id` and 1 more.
- `pub fn get_optional(&self, path: &str) -> Result<Option<Value>, String>` — `Self::get` for a route whose 404 says that what it looks for is not there, such as coverage with no report: `None` then, not an error. Any other failure is the backend's error, as with `get`.
- `pub fn put(&self, path: &str, body: &Value) -> Result<Value, String>` — public method, returns `Result<Value, String>`.
- `pub fn post(&self, path: &str, body: &Value) -> Result<Value, String>` — public method, returns `Result<Value, String>`; called by `Backend::decide_proposals`, `Backend::repo_id`, `Backend::review_proposal`, `Backend::shutdown`.
- `pub fn delete(&self, path: &str) -> Result<Value, String>` — public method, returns `Result<Value, String>`.
- `pub fn repo_id(&self, path: &str) -> Result<String, String>` — id of the repository at `path`, registering it on first use.
- `decide_proposals` — approve (`approve` true) or reject several proposals of `repo` in one call. One result per id, in the order given: a proposal that cannot be decided does not stop the others. An older backend has no such route; the error says so, and the proposals can still be decided one by one.
- `pub fn proposals(&self, repo: &str) -> Result<Value, String>` — the proposals of `repo` that wait, as the backend lists them.
- `pub fn proposal(&self, repo: &str, id: &str) -> Result<Value, String>` — one proposal of `repo` with its patch, the text it proposes and the pictures it would add.
- `review_proposal` — A reviewing agent's decision about the pending proposal `id` of `repo`: `decision` is `approve` or `hold`, `by` says who decides and `reason` why a person has to decide (required for `hold`). A hold leaves the proposal pending. The backend refuses to approve a proposal that deletes notes, whatever the client. An older backend has no such route; the error says so.

And 10 more items.

## Depends on

- [[cw-client]] — uses `DecideResult`, `Origin`, `SHUTDOWN_CONNECT_TIMEOUT`, `STARTS`
- [[cw-core]] — uses `CLIENT_HEADER`, `VERSION`
- [[Remote Module]] — uses `saved_in`, `token_in`
- [[Logs Module]] — uses `path`
- [[Paths Module]] — uses `data_dir`

## Used by

- [[cw-client]] — from `a_backend_still_starting_holds_up_a_start_however_long_it_takes`, `a_backend_that_ends_unanswered_while_waited_for_is_replaced_once`, `a_backend_that_listened_and_is_silent_now_holds_up_no_start`, `a_backend_without_the_decide_route_says_so_by_its_status`
- [[codewiki-app]] — from `AppView`, `backend_to_stop`, `connect_remote`, `embed_step`
- [[Repos Module (app)]] — from `Reached`, `load_notes`, `reach`, `registered_repos`
- [[codewiki-mcp]] — from `decide_proposal`, `get_proposals`
- [[Bridge Module]] — from `connected`, `visible_repos`
- [[Projects Module]] — from `close_listed`, `get_visible`
- [[Bridge]] — from `Bridge`, `call`
- [[Tool Use Module]] — from `backend_worker`

## Tested by

24 tests inline in `crates/cw-client/src/lib.rs`.

- [[Tests of cw-client]] — `crates/cw-client/tests/log_secrets.rs`

```sh
cargo test -p cw-client --lib tests::
cargo test -p cw-client --test log_secrets
```

## What the tests protect

Two kinds of tests reach `Backend`. The tests in `crates/cw-client/src/tests.rs` run it against small fake backends on local sockets. They hold these promises:

- The environment names the backend first, and an address without its token is an error, never a fall back. A saved backend is used and never replaced by a local one.
- `find` uses a running backend and starts none. Only an older backend is replaced.
- `stop` asks with the token and waits until the backend is gone. Asking a dead backend fails at once.
- Only a client that names itself sends the client header, and a backend without the status route has no status.
- A backend without the decide or review route says so by its status, and one that has the route keeps its own reason. Batch results keep their order.
- `get_optional` takes a 404 as nothing there.
- Start rules: a start waits for the backend this program is starting, one still starting holds up a start however long it takes, one that ends unanswered is replaced once even with two callers, and one that listened and is silent holds up nothing. No backend starts while starts are held.
- A logged route has no query. A missing backend program is told in plain words with only the file name.

The second test, `log_secrets`, has its own program. It sends a search and a write with the log at Trace and asserts that the log never holds the token, the query, the body, an authorization header, or a line from the HTTP client libraries.

Unprotected: a real `codewiki serve`, the 30 second wait, the 600 second timeout, and the name fallback of `repo_id`. The start-rule tests and the saved-backend test are compiled on Windows only, since they use `ping` as a stand-in process.

## Gotchas

- A named backend that fails is an error. `connect` never falls back to a local backend, because that would show other wikis or none.
- `stop` refuses nothing for remote origins, so callers check `is_remote` first: a named backend is not the client's to stop.
- `shutdown` limits connecting to 100 ms. The app asks as it quits and GPUI waits only 200 ms; a refused Windows connection otherwise takes about 2 seconds.
- `stop` waits up to 30 seconds, because the backend finishes running requests first.
- `hold_starts(true)` makes `start` fail while an update replaces the programs.
- A start that finds its own child ended says so at once, with the exit status and the path of the backend log. A start that waited for another caller's child starts one new backend, once.
- The spawned backend gets no console window on Windows. A console made it wait 147 s to serve in a clean-Windows test.
- It is also started with the normal priority class. The app puts itself at idle priority when idle (efficiency mode), and a child would inherit that; the backend serves coding agents too.
- Requests time out after 600 seconds; `status` uses 3 seconds.
- Keep tokens out of the log. `noted` logs no query, token or body, and `cw_core::logs` keeps no Debug or Trace line from other crates, because `ureq` writes the full address with its query. Do not log a request path without `route`.
- `decide_proposals` and `review_proposal` turn a 404 or 405 with no error body into a message to update the backend.
- `status` does not go through `noted`, so it leaves no request line.

## See also

- [[_index]]
- [[cw-client]]
