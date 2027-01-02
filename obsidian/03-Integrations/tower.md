---
tags: [integration]
---

# tower

> `tower` is a library of reusable service building blocks for clients and servers.

## What it does

`tower` is a library of reusable service building blocks for clients and servers. In CodeLore it is used for one thing: its `ServiceExt::oneshot`, which sends a single request into the server's axum router in memory. Tests then call the HTTP API without opening a port.

## Used for

Imported by 3 source files. Main users:

- [[cl-server]] — imports `ServiceExt`
- [[Api Module]] — imports `ServiceExt`

## Configuration

- `crates/cl-server/Cargo.toml` — declares the dependency: version `0.5.3`, locked `0.5.3`, features `util`

## Wire-up

`crates/cl-server/Cargo.toml` enables the `util` feature, which holds `ServiceExt`. The API unit tests, the API integration tests and the embedding job tests import `tower::ServiceExt`. Each builds a request, takes the router (a clone of the app's, or one built for that call) and awaits `oneshot(request)` to get the response. The server's own code does not import it.

## Auth mode

Not applicable. `tower` does no authentication. A test sends its requests straight to the router, so they bypass the network, and the server's own checks apply only if the router itself has them.

## Gotchas

- `oneshot` consumes the service, so a test that keeps its router clones it for each request.
- Calling the router in memory skips the real listener, so socket binding and network errors are not exercised. One embedding job test runs `serve` and talks to it over a real socket for that reason.
- The `util` feature is needed, or `ServiceExt` is not available.

## See also

- [[_index]]
