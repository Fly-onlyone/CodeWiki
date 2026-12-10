---
tags: [architecture, flow]
---

# codewiki-mcp Startup Flow

> Call sequence from the `main` entry point of `codewiki-mcp` across 5 parts of the codebase.

## Source

- `crates/codewiki-mcp/src/main.rs` — entry point

## How it works

```mermaid
sequenceDiagram
    autonumber
    participant p0 as codewiki-mcp
    participant p1 as cw-telemetry
    participant p2 as Logs Module
    participant p3 as Scrub Module
    participant p4 as Group Module
    p0->>p1: init()
    p1->>p2: init_with()
    p1->>p3: event()
    p1->>p4: fingerprint()
    p1->>p3: breadcrumb()
```

`main` is async. First it calls `cw_telemetry::init` with the name `mcp` and the Info level. That sets up the log through the [[Logs Module]], with the log file and standard error as sinks, and installs the [[Scrub Module]] hooks (`event` and `breadcrumb`), which strip paths and request data from error reports.

Then it builds a `Bridge` with 29 tools and calls `serve` on the stdio transport. The backend connection is made on the first tool call, by `connected`, so listing the tools never starts a backend. If the host closes the pipe before its first message, `main` logs a warning and returns failure. Any other failure logs an error and returns failure. A clean close returns success.

Each tool call goes through `call_tool`. It first runs `screen` on a blocking thread, which reads the list of folders kept from coding agents and refuses calls for those folders. A refusal is returned as normal text, not as an error. Only then does the router run the tool. Inside it, `Bridge::call` checks the repository the call really reaches against the same list, and `answered` turns a late refusal into text too.

`Bridge::call` also reads the owner's switch "Agents may open new projects" at every call. With it off, a folder not in the project list is refused and nothing is added; if the folder is a linked git worktree of a listed project, the refusal says so. With it on, the backend registers the folder on first use. `close_project` removes an entry from the list only, and only when the owner turned on "Agents may close projects".

A `list_waiting_notes` call with `claim` gets an agent id from `ClaimIds`. `submit_note` sends the id its note was listed under, so note writers never share notes.

## Depends on

- [[codewiki-mcp]]
- [[cw-telemetry]]
- [[Logs Module]]
- [[Scrub Module]]
- [[Group Module]]

## Gotchas

- Standard output carries the MCP protocol. Nothing else may be printed there. Logs go to the log file and to standard error.
- The bridge connects to the backend lazily. A failed start is not kept, so the next tool call tries again. A kept backend that no longer answers is dropped and a new one is found. This matters because the app stops the backend when it installs an update.
- The refusal check runs before the router, so a closed folder starts no backend. Only a `repo` argument that is an id or a name needs the backend, for one repository listing.
- A list of kept folders that cannot be read refuses the call. It never counts as an empty list.
- A host that only checks the program starts, then closes the pipe, is a warning in the log. It makes no error report.
- Tools that cover many repositories (`list_repos`, `get_workspace`, workspace contracts) drop the repositories whose folders are kept from agents.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
