---
tags: [core, cl-client]
---

# Backend

> `Backend` struct defined in `cl_client` with 33 methods.

## What it does

`Backend` is the handle a client holds to talk to the CodeLore backend over HTTP. It knows the backend's address, its bearer token and how the client came to it (`Origin`: named by `CODELORE_URL`, saved in the app's settings, or local). The app and the MCP bridge in [[codelore-mcp]] both use it, so neither keeps an index of its own. The old `CODEWIKI_URL` and `CODEWIKI_TOKEN` still work when the new names are not set.

## Source

- `crates/cl-client/src/lib.rs` — definition of `Backend`

## How it works

`connect` picks a backend in a fixed order.

1. `named` first. `CODELORE_URL` (or the legacy name) wins, and needs the token variable too. Otherwise a backend saved in settings is used when marked in use, after its token is read ([[Remote Module]]) and `/v1/health` answers.
2. Else the backend that `backend.json` in the data directory names is probed. One that answers is used; if it is older than this program (`is_older`), `stop` tries to replace it. A newer or unreadable version is kept. A busy one is used too.
3. Else `codelore serve` is started, and the client waits up to 30 seconds for `backend.json` to name a backend that answers. A process-wide `STARTS` lock allows one start at a time ([[Local Module]]).

`find` is the same lookup but never starts anything and returns `Ok(None)` when nothing runs.

`health` tells three things apart: a version, `Refused` (nothing listens) and `Silent` (no answer in time). On this machine the connect step is bounded to one second. `poll_status` also says whether a local backend that did not answer is busy: nothing refused the request and its process has not ended.

Requests go through `get`, `put`, `post` and `delete`. Each adds the bearer header through `authorized`, and a client that called `with_client` also sends the client header. Each is wrapped in `noted`, which writes one Debug line: method, route without query, and status. An error answer becomes the backend's own `error` text, or `backend returned <status>`. A request that fails because the backend is refused, reset or timed out gives one plain sentence from `request_failure`. `repo_id` registers a path, and when that fails it matches known repositories by id or folder name.

## Items

Declared as `pub struct Backend`.

Members:

- `pub fn find() -> Result<Option<Self>, String>` — find a backend that runs, and never start one: the one named by `CODELORE_URL` or in the app's settings, or else the one on this machine that `backend.json` names, when it answers `/v1/health`. `Ok(None)` when nothing is named and no backend runs here.
- `pub fn connect() -> Result<Self, String>` — find a backend, starting a local one if needed: never one beside a local backend that runs, busy or not.
- `pub fn url(&self) -> &str` — base URL of the backend this client talks to.
- `pub fn origin(&self) -> Origin` — how this client came to its backend.
- `pub fn is_remote(&self) -> bool` — whether the backend was named, by `CODELORE_URL` or in the app's settings, rather than found or started on this machine. A named backend is not this client's to stop.
- `pub fn shutdown(&self) -> Result<(), String>` — ask the backend to stop once its running requests are done.
- `pub fn shutdown_within(&self, timeout: Duration) -> Result<(), String>` — `Backend::shutdown`, waiting `timeout` at most for the answer, as the app does when it quits: GPUI gives it 200 ms, and a backend that is suspended takes the connection and never answers.
- `pub fn is_same(&self, other: &Backend) -> bool` — whether `other` is this backend: the same address and token.
- `pub fn answers(&self) -> bool` — whether the backend still answers `/v1/health`.
- `pub fn stop(&self) -> bool` — stop the backend and wait until it no longer answers. Returns false when it could not be asked or is still running after `STOP_TIMEOUT`.
- `pub fn with_client(mut self, client: &'static str) -> Self` — the same backend, with every request saying what this client is. The MCP bridge passes `MCP_CLIENT`, so the backend can tell the app when an agent last called. The app itself sends nothing.
- `pub fn status(&self) -> Result<Option<Value>, String>` — what the backend is doing (`GET /v1/status`): the wiki updates that are running and when a bridge last called. `None` from a backend too old to have the route.
- `pub fn poll_status(&self) -> Result<Option<Value>, Unanswered>` — `Self::status`, saying of a backend that did not answer whether it is busy or gone, for the app's poll: a busy one is kept.
- `pub fn get(&self, path: &str) -> Result<Value, String>` — public method, returns `Result<Value, String>`; called by `Backend::get_optional`, `Backend::poll_status`, `Backend::proposal`, `Backend::proposals` and 1 more.
- `pub fn get_optional(&self, path: &str) -> Result<Option<Value>, String>` — `Self::get` for a route whose 404 says that what it looks for is not there, such as coverage with no report: `None` then, not an error. Any other failure is the backend's error, as with `get`.
- `pub fn post(&self, path: &str, body: &Value) -> Result<Value, String>` — public method, returns `Result<Value, String>`; called by `Backend::ask_shutdown`, `Backend::decide_proposals`, `Backend::repo_id`, `Backend::review_proposal`.
- `pub fn delete(&self, path: &str) -> Result<Value, String>` — public method, returns `Result<Value, String>`.
- `pub fn repo_id(&self, path: &str) -> Result<String, String>` — id of the repository at `path`, registering it on first use.
- `decide_proposals` — approve (`approve` true) or reject several proposals of `repo` in one call. One result per id, in the order given: a proposal that cannot be decided does not stop the others. An older backend has no such route; the error says so, and the proposals can still be decided one by one.
- `review_proposal` — A reviewing agent's decision about the pending proposal `id` of `repo`: `decision` is `approve` or `hold`, `by` says who decides and `reason` why a person has to decide (required for `hold`). A hold leaves the proposal pending. The backend refuses to approve a proposal that deletes notes, whatever the client. An older backend has no such route; the error says so.

And 13 more items.

## Depends on

- [[cl-client]] — uses `DecideResult`, `Origin`, `SHUTDOWN_CONNECT_TIMEOUT`, `STARTUP_TIMEOUT`
- [[Local Module]] — uses `Process`, `STARTS`, `spawn_backend`
- [[Remote Module]] — uses `saved_in`, `token_in`
- [[cl-core]] — uses `CLIENT_HEADER`
- [[Env Module]] — uses `var_with`
- [[Paths Module]] — uses `data_dir`

## Used by

- [[cl-client]] — from `a_backend_without_the_decide_route_says_so_by_its_status`, `a_backend_without_the_review_route_says_so_by_its_status`, `a_backend_without_the_status_route_has_no_status`, `a_request_leaves_no_token_query_or_body_in_the_log`
- [[codelore-app]] — from `AppView`, `backend_to_stop`, `connect_remote`, `embed_step`
- [[Local Module]] — from `a_backend_that_ends_unanswered_while_waited_for_is_replaced_once`, `a_backend_that_finds_the_lock_held_hands_over_to_the_holder`, `a_backend_that_listened_and_is_silent_now_is_waited_for_until_it_ends`, `a_held_lock_means_adopting_not_starting`
- [[Repos Module (app)]] — from `Reached`, `load_notes`, `reach`, `registered_repos`
- [[Bridge Module]] — from `connected`, `connected_with`, `visible_repos`
- [[codelore-mcp]] — from `decide_proposal`, `get_proposals`
- [[Projects Module]] — from `close_listed`, `get_visible`
- [[Bridge]] — from `Bridge`, `call`

## Tested by

19 tests inline in `crates/cl-client/src/lib.rs`.

- [[Tests of cl-client]] — `crates/cl-client/tests/log_secrets.rs`

```sh
cargo test -p cl-client --lib tests::
cargo test -p cl-client --test log_secrets
```

## What the tests protect

The tests in `crates/cl-client/src/tests.rs` run `Backend` against small fake backends on local sockets. They hold these promises:

- The environment names the backend first, under the new `CODELORE_` names, with the legacy `CODEWIKI_` names as a fallback that the new ones win over. An address without its token is an error, never a fall back. A saved backend is used and never replaced by a local one (Windows only).
- `find` uses a running backend and starts none. Only an older version counts as one to replace.
- `stop` asks with the token and waits until the backend is gone. Asking a dead backend to stop fails at once.
- Only a client that names itself sends the client header, and a backend without the status route has no status.
- A backend without the decide or review route says so by its status, and one that has the route keeps its own reason. Batch results keep their order.
- `get_optional` takes a 404 as nothing there.
- A loopback address is told from another machine by its text.
- A check finds a dead address and a wrong token.
- A logged route has no query. A missing backend program and a backend that does not answer are told in plain words.

The tests of [[Local Module]] hold the start rules and the busy or gone answer of `presence` and `poll_status`.

The `log_secrets` test has its own program. It sends a search and a write with the log at Trace and asserts that the log holds the client's own request lines but never the token, the query, the body, an authorization header, or a line from the HTTP client libraries.

Unprotected: a real `codelore serve`, the 30 second wait, the 600 second timeout, and the name fallback of `repo_id`.

## Gotchas

- A named backend that fails is an error. `connect` never falls back to a local backend, because that would show other wikis or none.
- `stop` refuses nothing for remote origins, so callers check `is_remote` first: a named backend is not the client's to stop.
- `shutdown` limits connecting to 100 ms. The app asks as it quits and GPUI waits only 200 ms; a refused Windows connection otherwise takes about 2 seconds.
- `health` on a loopback address limits connecting to one second, and a timeout there counts as refused, because Windows takes about two seconds to refuse a connection.
- `stop` waits up to 30 seconds, because the backend finishes running requests first.
- `hold_starts(true)` makes a start fail while an update replaces the programs.
- A start that finds its own child ended says so at once, with the exit status and the path of the backend log.
- The spawned backend gets no console window on Windows. A console made it wait 147 s to serve in a clean-Windows test.
- It is started with the normal priority class. The app puts itself at idle priority when idle, and a child would inherit that; the backend serves coding agents too.
- Requests time out after 600 seconds; `status` uses 3 seconds.
- Keep tokens out of the log. `noted` logs no query, token or body, and `cl_core::logs` keeps no Debug or Trace line from other crates such as `ureq`, which writes the full address with its query. Do not log a request path without `route`.
- `decide_proposals` and `review_proposal` turn a 404 or 405 with no error body into a message to update the backend.
- `status` does not go through `noted`, so it leaves no request line.

## See also

- [[_index]]
- [[cl-client]]
