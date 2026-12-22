---
tags: [architecture, flow]
---

# codelore-mcp Startup Flow

> Call sequence from the `main` entry point of `codelore-mcp` across 9 parts of the codebase.

## Source

- `crates/codelore-mcp/src/main.rs` — entry point

## How it works

```mermaid
sequenceDiagram
    autonumber
    participant p0 as codelore-mcp
    participant p1 as Paths Module
    participant p2 as cl-telemetry
    participant p3 as Logs Module
    participant p4 as Resolved
    participant p5 as Scrub Module
    participant p6 as Group Module
    participant p7 as Env Module
    participant p8 as Settings Module (cl-core)
    p0->>p1: move_legacy_folders()
    p0->>p2: init()
    p2->>p3: init_with()
    p1->>p4: load()
    p2->>p5: event()
    p2->>p6: fingerprint()
    p2->>p5: breadcrumb()
    p1->>p7: var_os_with()
    p4->>p8: load()
```

`main` in `crates/codelore-mcp/src/main.rs` starts the bridge between a coding agent and the CodeLore backend. The agent talks to it over standard input and output.

1. It renames the data folders of the old CodeWiki name to CodeLore's, once (`move_legacy_folders`), before anything opens a file there.
2. It starts logging and error reports with `cl_telemetry::init` under the name `mcp`. The log goes to `mcp.log` and to standard error, never to standard output, which carries the protocol.
3. It builds a `Bridge` and serves it over stdio with the rmcp library.
4. It waits until the agent closes the connection, and returns success. An error while serving is logged and returns failure.

The tools themselves, the guard that keeps agents out of closed folders and the calls to the backend live in the other modules of the crate. They do not run at startup.

## Depends on

- [[codelore-mcp]]
- [[Paths Module]]
- [[cl-telemetry]]
- [[Logs Module]]
- [[Resolved]]
- [[Scrub Module]]
- [[Group Module]]
- [[Env Module]]
- [[Settings Module (cl-core)]]

## Gotchas

- Nothing but the protocol may be printed to standard output. A stray `println!` would corrupt the stream.
- If the agent's host closes the connection before its first message, the bridge logs a warning, not an error. The host may only have checked that the program starts, and an error record would be an empty report.
- The folder rename must stay first, or the bridge could create a second, empty data folder beside the old one.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
