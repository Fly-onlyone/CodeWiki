---
tags: [core, codewiki-files, folder]
---

# Guest Folder

> PowerShell source folder `scripts/vm/guest` of `CodeWiki` with 18 source files, mapped at file level.

## What it does

These scripts run inside the Hyper-V test guest, not on the host. The host test in [[Vm Folder]] copies them in and calls them. They fall into four groups:

- the helper that runs guest scripts fast (`agent.ps1`);
- the inspectors: `probe.ps1` (machine facts), `sampler.ps1` (resource use) and `efficiency.ps1` (what Windows says of the CodeLore programs' efficiency mode, cases EF1 to EF3);
- the stand-in servers: `update-server.ps1` for GitHub's release API, `embed-server.ps1` for an embedding server, and `serve-logged.ps1` to keep a real model server's output;
- the setup tools: `harden.ps1` for Windows protection and `update-windows.ps1` for Windows Update.

The `mcp-*.ps1` scripts act as a coding agent that talks to the `codelore-mcp` bridge over stdio. The rig also tests an upgrade from CodeWiki 0.10.x, so some scripts keep the old CodeWiki names on purpose.

## Source

- `scripts/vm/guest/agent.ps1` — PowerShell, 300 lines
- `scripts/vm/guest/harden.ps1` — PowerShell, 228 lines
- `scripts/vm/guest/probe.ps1` — PowerShell, 226 lines
- `scripts/vm/guest/writer-load.ps1` — PowerShell, 216 lines
- `scripts/vm/guest/scan-race.ps1` — PowerShell, 178 lines
- `scripts/vm/guest/mcp-proposals.ps1` — PowerShell, 116 lines
- `scripts/vm/guest/mcp-projects.ps1` — PowerShell, 115 lines
- `scripts/vm/guest/mcp-flood.ps1` — PowerShell, 111 lines
- `scripts/vm/guest/mcp-brief.ps1` — PowerShell, 106 lines
- `scripts/vm/guest/suspend.ps1` — PowerShell, 106 lines

## How it works

### Run and inspect

`agent.ps1` polls a folder for requests, runs each script in a child `powershell.exe` or a runspace, and writes a `.done` file. `probe.ps1` prints one JSON picture of the machine: CodeLore processes, backend health, registry, folders and crash events. Keys for CodeWiki leftovers end in `Old`. `efficiency.ps1` reads each program's priority and efficiency mode. `suspend.ps1` freezes a backend for a while and samples which backends run.

### Race fixture

`scan-race.ps1` deletes files, or replaces them with folders, while `codelore update` reads a repository.

### Stand-ins

`embed-server.ps1` answers `/v1/models` and `/v1/embeddings` with hashed word vectors. `update-server.ps1` stands in for GitHub's release API and serves every CodeLore or CodeWiki zip in its folder, with checksums, as one release.

### Setup tools

`harden.ps1` turns Windows protection up, step by step, and prints a JSON summary. `-Audit` moves named attack surface rules to audit.

### Agent stand-ins

The `mcp-*.ps1` scripts speak JSON-RPC to the bridge as a coding agent would. `mcp-tool` calls one tool, `mcp-brief` reads a brief, `mcp-write` checks refusals and claims, `mcp-flood` writes a list of notes (several copies run at once), and `mcp-proposals` and `mcp-projects` change a settings file, test, then restore it. `writer-load.ps1` runs many note writers straight against the backend and times every call.

## Items

Folder `scripts/vm/guest`, inside [[Vm Folder]] of [[CodeWiki (codewiki-files)]].

Holds 18 source files with 2267 lines in 1 folder: 18 in PowerShell.

Files:

- `agent.ps1` — PowerShell, 300 lines
- `efficiency.ps1` — PowerShell, 99 lines
- `embed-server.ps1` — PowerShell, 104 lines
- `harden.ps1` — PowerShell, 228 lines
- `mcp-brief.ps1` — PowerShell, 106 lines
- `mcp-flood.ps1` — PowerShell, 111 lines
- `mcp-projects.ps1` — PowerShell, 115 lines
- `mcp-proposals.ps1` — PowerShell, 116 lines
- `mcp-tool.ps1` — PowerShell, 65 lines
- `mcp-write.ps1` — PowerShell, 102 lines
- `probe.ps1` — PowerShell, 226 lines
- `sampler.ps1` — PowerShell, 56 lines
- `scan-race.ps1` — PowerShell, 178 lines
- `serve-logged.ps1` — PowerShell, 19 lines
- `suspend.ps1` — PowerShell, 106 lines
- `update-server.ps1` — PowerShell, 72 lines
- `update-windows.ps1` — PowerShell, 48 lines
- `writer-load.ps1` — PowerShell, 216 lines

## Gotchas

- Scripts run under Windows PowerShell 5.1: `mcp-tool.ps1` turns its base64 JSON into a hashtable by hand, and `embed-server.ps1` casts vectors to `double[]` so they serialize as arrays.
- `harden.ps1` only turns protection up. Defender's definition update can say it failed and still bring new definitions, so the step judges their age.
- LSA protection applies after the next restart.
- CodeWiki 0.10.x takes only the CodeWiki-named zip, so for its update cases the folder holds only that copy.
- `mcp-write.ps1` claims only a few notes, because a claim holds them for 30 minutes.
- The agent ends itself when an in-process script times out.
- `scan-race.ps1` is a race: it reports whether the update ended before the delete.
- `suspend.ps1` drops a log line rather than end the hold early, after a failed write once did that.
- `suspend.ps1` only touches processes named `codelore` or `codewiki`.
- The stand-in servers stop on `/stop`.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
- [[Vm Folder]]
