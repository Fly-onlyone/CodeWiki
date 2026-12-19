---
tags: [core, codelore, module]
---

# Serve Module

> `codelore serve`: run the backend HTTP server.

## What it does

This is the `codelore serve` command. It starts the backend: an HTTP server that the desktop app, the MCP bridge and other clients talk to. It takes the lock that allows one backend for each data directory, picks the access token, tells local clients where to connect, runs the server until Ctrl+C, and removes its connection file on exit.

## Source

- `crates/codelore/src/serve.rs` — module `codelore::serve`

## How it works

`lock` runs first, before anything else of the backend. It calls `backend_lock::acquire`. When another backend holds the lock, the process prints a message and exits with `HELD_EXIT`, the status that clients read as "use that backend".

Then `run` does these steps:

1. It reads the token through `Named::from_env`: `CODELORE_TOKEN`, else the legacy `CODEWIKI_TOKEN`. An empty value counts as unset. With no token, it makes a random 64-character hex token, but only when the host is a loopback address. On any other address it refuses to start.
2. It builds a `ServerConfig`. Settings may be changed only when the host is loopback. The webhook secret is read the same way.
3. It cleans up removed features. It drops the old AI writer's settings and moves the removed built-in embedder to `local`, deleting its models. It logs a warning for any retired environment variable that is still set.
4. It loads the settings and configures the embedder, so the first log line names the real one.
5. It builds a tokio runtime and calls `cw_server::serve`. When the server is bound, `publish` writes `backend.json` into the data directory with the URL, the token and the process id.
6. After Ctrl+C the server finishes its running requests, `withdraw` removes the file, and the runtime shuts down within five seconds.

## Items

- `pub const TOKEN_ENV: &str` — environment variable carrying a fixed access token (used in Docker).
- `pub const BACKEND_FILE: &str` — file in the data directory that tells local clients how to connect.
- `fn random_token() -> Result<String>` — private function, returns `Result<String>`; called by `run`.
- `fn publish(data_dir: &Path, addr: SocketAddr, token: &str) -> Result<()>` — tell local clients (the app, the MCP bridge) where the backend listens.
- `fn names_process(text: &str, pid: u32) -> bool` — whether the connection file `text` was written by the process `pid`.
- `fn withdraw(data_dir: &Path)` — delete the connection file, if it is still this backend's. A backend asked to stop first finishes its running requests; a client that finds it not listening may by then have started the next backend, whose file must stay.
- `pub fn lock() -> std::result::Result<backend_lock::Lock, ExitCode>` — take the lock that keeps one backend to the data directory (`cw_core::backend_lock`), before anything of the backend runs: before it tidies the settings, before it binds. The backend holds it for as long as it runs. When another backend holds it, say so and give the status its client knows (`backend_lock::HELD_EXIT`): the client then uses that one.
- `fn lock_in(data_dir: &Path) -> std::result::Result<backend_lock::Lock, backend_lock::Refused>` — private function; called by `lock`.
- `struct Named` — the secrets the environment gives the backend, each read under its `CODELORE_` name, else its legacy `CODEWIKI_` one.
- `pub fn run(host: IpAddr, port: u16) -> Result<()>` — public function, returns `Result<()>`; called by `run`.

## Depends on

- [[Backend Lock Module]] — uses `HELD_EXIT`, `Lock`, `Refused`, `acquire`
- [[Settings Module (cw-core)]] — uses `drop_retired`, `process_env`, `retire_builtin`, `retired_in_use`
- [[Error]] — uses `external`, `invalid`, `io`
- [[Semantic Module]] — uses `configure`, `embedder`
- [[cw-server]] — uses `serve`
- [[Env Module]] — uses `var_with`
- [[Error Module]] — uses `Result`
- [[Paths Module]] — uses `data_dir`

## Used by

- [[codelore]] — from `main`
- [[Commands Module (codewiki)]] — from `run`

## Tested by

3 tests inline in `crates/codelore/src/serve.rs`.

```sh
cargo test -p codelore serve::
```

## What the tests protect

The inline tests hold three promises.

- The token and the webhook secret are read under the new `CODELORE_` name first and the legacy `CODEWIKI_` name second. An empty new value counts as unset, so it does not fall back to the old one.
- `names_process` says a connection file belongs to the process whose pid it holds. It is false for another pid, for text that is not JSON, and for JSON with no pid. `withdraw` relies on this so that a backend shutting down never deletes the file of the backend that started after it.
- A second lock on one data directory is refused while the first is held, and works again after the first is dropped.

Unprotected by tests here: the refusal to start on a non-loopback host without a token, the cleanup of retired settings, `publish` writing `backend.json`, the host shown for an all-interfaces bind, the exit status and message of `lock`, and the Ctrl+C shutdown with its five second limit. Those paths start a real server and only a run of `codelore serve` exercises them.

## Gotchas

- `withdraw` deletes `backend.json` only if its pid is this process. A client may already have started the next backend while this one was finishing, and that file must stay.
- A host that is not loopback needs a token in `CODELORE_TOKEN` (or the legacy `CODEWIKI_TOKEN`). Without it the command fails at once, so no one is tempted to turn auth off.
- A bind to an unspecified address (all interfaces) publishes `127.0.0.1` as the host, because that is where local clients can connect.
- The runtime is shut down with a five second limit. A job's embedder batch may be in a blocking task that only ends when the embedding server answers, and Quit waits five seconds at most.
- The connection file holds the token in plain text. Treat the data directory as private.
- The lock is taken by `lock`, not by `run`. A caller that skips `lock` can start a second backend on the same folder.

## See also

- [[_index]]
- [[codelore]]
