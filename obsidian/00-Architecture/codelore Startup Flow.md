---
tags: [architecture, flow]
---

# codelore Startup Flow

> Call sequence from the `main` entry point of `codelore` across 11 parts of the codebase.

## Source

- `crates/codelore/src/main.rs` — entry point

## How it works

```mermaid
sequenceDiagram
    autonumber
    participant p0 as codelore
    participant p1 as Paths Module
    participant p2 as Hook Module
    participant p3 as Agents Module
    participant p4 as cw-telemetry
    participant p5 as Logs Module
    participant p6 as Serve Module
    participant p7 as Commands Module (codelore)
    participant p8 as Error
    participant p9 as Tool Use Module
    participant p10 as Agents Off Module
    p0->>p1: move_legacy_folders()
    p0->>p2: run()
    p0->>p3: run()
    p0->>p4: init()
    p0->>p5: init_console()
    p0->>p6: lock()
    p0->>p7: run()
    p0->>p8: user_message()
    p2->>p9: tool_use_hook()
    p0->>p4: sending()
    p0->>p4: send_test_report()
    p3->>p10: unreadable()
    p3->>p10: file()
    p3->>p10: normalize()
```

`main` in `crates/codelore/src/main.rs` runs first as the command line, the backend and the agent hook. The diagram shows the calls that leave the file. In words:

1. It renames the data folders of the old CodeWiki name to CodeLore's, once, through `move_legacy_folders`. This comes before anything opens a file there.
2. It parses the arguments with clap. A parse error of a `hook` command is swallowed and the exit status is 0, so a wrong argument never disturbs a coding agent.
3. Three commands leave early. `hook` runs inside `catch_unwind` with a silent panic hook, and always exits with 0. `sentry-test` sends one test report. `agents` edits the list of folders closed to coding agents.
4. Every other command sets up its log. The `serve` command starts `cw_telemetry::init` with the name `backend`, so only the backend sends error reports. A command prints warnings and errors only, through `init_console`.
5. The backend takes `serve::lock` and keeps it until `main` returns: one backend for each data folder.
6. `commands::run` carries out the command. If the backend fails, the error goes to the log. Any other command prints `error:` and the last line of the error, in plain words, with exit status 1.

## Depends on

- [[codelore]]
- [[Paths Module]]
- [[Hook Module]]
- [[Agents Module]]
- [[cw-telemetry]]
- [[Logs Module]]
- [[Serve Module]]
- [[Commands Module (codelore)]]
- [[Error]]
- [[Tool Use Module]]
- [[Agents Off Module]]

## Gotchas

- The hook must never print on a failure. A wrong argument, a panic and an error all end with status 0 and no text.
- Telemetry runs only for `serve` and `sentry-test`. A short command never sends a report.
- The lock is a value kept alive in `main`. Dropping it early would allow a second backend on the same data folder.
- `serve` listens on loopback by default. Any other address needs `CODELORE_TOKEN`.
- The folder rename here must stay first, or a command could create a new empty CodeLore folder beside the old one.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
