---
tags: [integration]
---

# tokio

> External crate `tokio`, imported by 3 source files.

## What it does

An event-driven, non-blocking I/O platform for writing asynchronous I/O backed applications.

## Used for

Imported by 3 source files. Main users:

- [[Gate Module]] — imports `sync::OwnedSemaphorePermit`, `sync::Semaphore`
- [[Pending Module]] — imports `sync::watch`
- [[cl-server]] — imports `sync::Notify`

## Configuration

- `crates/cl-server/Cargo.toml` — declares the dependency: version `1.54.1`, locked `1.54.2`, features `macros`, `net`, `rt-multi-thread`, `signal`, `sync`, `time`
- `crates/codelore-mcp/Cargo.toml` — declares the dependency: version `1.54.1`, locked `1.54.2`, features `io-std`, `macros`, `rt-multi-thread`
- `crates/codelore/Cargo.toml` — declares the dependency: version `1.54.1`, locked `1.54.2`, features `macros`, `net`, `rt-multi-thread`, `signal`

## See also

- [[_index]]
