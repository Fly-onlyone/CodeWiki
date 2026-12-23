---
tags: [core, cl-server]
---

# cl-server

> HTTP API of the CodeLore backend.

## What it does

cl-server is the HTTP API of the CodeLore backend. It serves data only, with no web frontend. The app, the MCP bridge and git hosts talk to it. Every route except `/v1/health` needs `Authorization: Bearer <token>`. `/v1/hooks/git` is signed with the webhook secret instead, because a git host cannot send the token. The secret comes from `CODELORE_WEBHOOK_SECRET`.

`POST /v1/shutdown` stops the server; the app calls it on quit and before an update replaces the programs. `GET /v1/status` reports running updates, the last bridge call, waiting proposals per repository, and `notes_rev`. That counter moves whenever a wiki's notes change, whoever made the change, or a claim on a waiting note changes. A change made without the backend, such as `codelore update` on the command line or a `git pull`, is found by looking at each vault's manifest file when the status is asked. So clients know when to list their notes again.

## Source

- `crates/cl-server/Cargo.toml` — package manifest
- `crates/cl-server/src/lib.rs` — crate root

## How it works

`serve` binds the address, tells the caller the bound port through `on_bound` (useful for port 0), and builds the shared state with `state`. It then makes the settings in effect the embedder of semantic search through `Host::configure_embedder`, and sets a one second inline embedding budget (`INLINE_BUDGET`). On a blocking task it takes the write lock and tidies the repository list with `mark_worktrees` and `prune_worktrees`, then starts `embed_job::resume`. At last it runs axum with `api::routes`.

The stop future ends on the caller's `shutdown` future or on the `stop` notify of `POST /v1/shutdown`. It also closes the embedding job, so a background job does not keep the process alive. Running requests finish first.

`router` builds the same router without a socket, for tests, and skips the start-up steps. `ServerConfig` holds the data folder, token, optional webhook secret, whether settings are writable, an environment reader and a `Host`. `Host` holds two hooks: `embedder`, which the background job asks for the embedder, and `configure_embedder`, which applies the settings to the process. Tests replace the `Host` hooks and the reader, so no model server is called.

Many agents that explain notes can call at once. The [[Gate Module]] lets only a few such calls run and answers the rest as busy after a minute. A sync that waited while another one ran is answered by it. A project that is already listed is found without waiting for the write lock, and the list of projects never waits for it to forget a gone worktree. The status route reports pending proposals by their ids, counted in the background by the [[Pending Module]]. See [[Api Module]] for routes and [[Inner]] for shared state.

## Items

Modules:

- [[Activity Module]] — what the backend is doing right now, for `GET /v1/status`.
- [[Api Module]] — routes and handlers.
- [[Claims Module]] — which waiting notes an agent holds.
- [[Embed Job Module]] — the background embedding job: the one long job that may run.
- [[Gate Module]] — how much work for note writers runs at once.
- [[Pending Module]] — how many proposals wait in each repository, for `GET /v1/status`.
- [[Repos Module]] — the list of repositories this backend manages, stored as `repos.json`.
- [[Settings Module (cl-server)]] — what the settings routes do: describe the settings in effect, and change the saved ones.
- [[Workspace Module (cl-server)]] — views across every repository the backend manages.

Defined at the crate root:

- [[ServerConfig]] — struct
- [[Host]] — what the backend asks of the program it runs in: the embedder it embeds with.
- `const INLINE_BUDGET: Duration` — how long each step of an update of a wiki embeds for before it leaves the rest to the background. The embedder that needs no model is through thousands of documents in that time; a neural one gets a batch or two in, so that the first search after an update finds something by meaning.
- `pub const WEBHOOK_SECRET_ENV: &str` — environment variable that holds the webhook secret.
- [[Inner]] — struct
- [[AppState]] — struct
- `fn state(config: ServerConfig) -> AppState` — private function, returns `AppState`; called by `router`, `serve`.
- `pub fn router(config: ServerConfig) -> Router` — build the router. Exposed so tests can drive it without a socket.
- `serve` — serve until `shutdown` resolves or a client calls `POST /v1/shutdown`. Requests already running are finished first. Returns the bound address through `on_bound` so callers can publish the port when asking for port 0.

## Depends on

- [[cl-core]] — uses `CLIENT_HEADER`, `MCP_CLIENT`, `VERSION`
- [[Semantic Module]] — uses `behind`, `configure`, `set_inline_budget`
- [[Service Module]] — uses `DOCUMENT_KINDS`, `open_existing_index_in`, `update_in`
- [[Hash Module]] — uses `hmac_sha256`, `sha256_hex`
- [[Repos Module]] — uses `mark_worktrees`, `prune_worktrees`
- [[Proposal Module]] — uses `create`, `get`
- [[Error]] — uses `external`, `invalid`
- [[LocalEmbedder]] — uses `LocalEmbedder`, `default`

## Used by

- [[Api Module]] — from `fixture`, `syncs_that_wait_together_run_once`
- [[Serve Module]] — from `run`

## Tested by

17 tests inline in the crate's source files, and 8 in test files beside them.

- [[Tests of cl-server]]
- [[Tests of cl-server (api.rs)]]

```sh
cargo test -p cl-server
```

## What the tests protect

The crate is tested through its router, in-process, with no model server, plus tests that run `serve` over a real socket.

The API suite holds:

- Only `/v1/health` and the signed git hook are open without the token, and the shutdown route ends `serve`.
- The status counts only bridge calls (an older CodeWiki bridge too), shows an update only while it runs, and counts pending proposals by their ids.
- Settings: defaults, saving, secrets never shown, a failed change changing nothing, environment-set values locked, and no changes from a server that listens beyond this machine.
- The repository flow: register, update, read notes, analysis routes, workspace views, linked worktrees, proposals, and the git webhook.
- Agents explain a note through the routes, and claims are lent to one agent.

The job suite is a program of its own, since it sets the process's embedder. It holds the background embedding job: one job at a time, cancel, failure with a reason, retry after a successful Test, one try at start, and the right vector for a note written while a job runs.

Tests inside the crate check the gate and the busy answer, that the project calls do not wait for a writer, that syncs which wait together run once, the proposal count, and the log and trace names.

Unprotected: the one second inline budget, the start-up tidying of worktrees, the default `Host` hooks, and `serve` failing to bind.

## Gotchas

- `settings_writable` is false for a server that listens beyond this machine. Otherwise a token holder could point a provider address at their own host and be sent the API key. The embedding job routes are closed for the same reason.
- With no webhook secret the git hook route answers 404.
- Embedding inside an update is limited to about one second. The rest runs in the background, so the first search after an update may find fewer results by meaning.
- Startup holds the write lock while it tidies the repository list, so a request that writes can wait a moment right after start.
- A 429 answer means the backend is busy and did nothing. The caller can send the same request again.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
