---
tags: [integration]
---

# tokio

> Tokio is the async runtime of the backend and of the MCP bridge.

## What it does

Tokio is the async runtime of the backend and of the MCP bridge. It runs the HTTP server, lets many requests wait without holding a thread each, and moves slow work such as SQLite, file reading and parsing to separate blocking threads.

## Used for

Imported by 3 source files. Main users:

- [[Gate Module]] — imports `sync::OwnedSemaphorePermit`, `sync::Semaphore`
- [[Pending Module]] — imports `sync::watch`
- [[cl-server]] — imports `sync::Notify`

## Configuration

- `crates/cl-server/Cargo.toml` — declares the dependency: version `1.54.1`, locked `1.54.2`, features `macros`, `net`, `rt-multi-thread`, `signal`, `sync`, `time`
- `crates/codelore-mcp/Cargo.toml` — declares the dependency: version `1.54.1`, locked `1.54.2`, features `io-std`, `macros`, `rt-multi-thread`
- `crates/codelore/Cargo.toml` — declares the dependency: version `1.54.1`, locked `1.54.2`, features `macros`, `net`, `rt-multi-thread`, `signal`

## Wire-up

The `serve` command in `crates/codelore/src/serve.rs` builds a multi-thread runtime and runs the backend on it. The bridge in `crates/codelore-mcp/src/main.rs` starts its own runtime with `#[tokio::main]`.

Inside the backend:

- `serve` in `crates/cl-server/src/lib.rs` binds a `TcpListener`, starts startup tidying with `spawn_blocking`, and stops on a `select!` between the shutdown future and a `Notify` that `POST /v1/shutdown` wakes.
- [[Gate Module]] uses `Semaphore` with a timeout to make note writers wait their turn.
- [[Pending Module]] counts proposals on a blocking thread and uses a `watch` channel to tell waiting requests that the count is over.

## Auth mode

Tokio is a library that runs inside the process. It signs in nowhere and needs no secret.

## Gotchas

- Do not block inside an async handler. Request work goes through `spawn_blocking`, and `Place::lock` in the gate must be called there.
- A blocking task goes on when its client hangs up. Whatever it must hold, such as a place in the gate, has to be moved into it.

## See also

- [[_index]]
