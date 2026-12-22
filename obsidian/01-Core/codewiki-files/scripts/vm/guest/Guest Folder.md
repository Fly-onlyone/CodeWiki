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
- `scripts/vm/guest/mcp-flood.ps1` — PowerShell, 111 lines
- `scripts/vm/guest/mcp-brief.ps1` — PowerShell, 106 lines
- `scripts/vm/guest/embed-server.ps1` — PowerShell, 104 lines
- `scripts/vm/guest/mcp-write.ps1` — PowerShell, 102 lines

## How it works

### Run and inspect

`agent.ps1` polls a folder for requests from the host, runs each script in a child `powershell.exe` or in a runspace of its own, and writes a `.done` file. `probe.ps1` prints one JSON document: the OS, CodeLore processes, backend health, registry values and crash events. It looks for both the CodeLore names and the older CodeWiki ones; keys that end in `Old` belong to CodeWiki.

### Race fixture

`scan-race.ps1` serves cases SC2 and SC3. It builds a Rust crate of many slow files (read first) and small ones (read last), and runs `codelore init`, then `codelore update`. A few seconds in, while the update still reads the slow files, it deletes the late files (SC2), or puts a folder in place of each file (SC3). It prints `key: value` lines: exit code, whether an I/O error showed, and how many notes name a late file.

### Stand-ins

`update-server.ps1` answers the latest-release call, the package download and `/stop`, and serves the CodeWiki-named zip that the old updater of 0.10.x asks for. `embed-server.ps1` answers `/v1/models` and `/v1/embeddings` with vectors made by hashing each word.

### Setup tools

`harden.ps1` runs elevated and turns protection up in named steps, each wrapped so one failure does not stop the rest. It waits up to two minutes for Defender, tries up to four sources for definitions, and ends with one JSON document of what is in force. With `-Audit` it only moves named attack surface reduction rules from block to audit.

### Agent stand-ins

Each `mcp-*.ps1` starts the bridge, speaks JSON-RPC and prints facts as text lines. `mcp-tool.ps1` calls one tool, `mcp-brief.ps1` reads a brief, `mcp-flood.ps1` writes a list of notes (case VM1 starts twelve copies), and `mcp-write.ps1` also checks refusals and claims. `mcp-proposals.ps1` and `mcp-projects.ps1` change a settings file, test, and put it back.

## Items

Folder `scripts/vm/guest`, inside [[Vm Folder]] of [[CodeWiki (codewiki-files)]].

Holds 18 source files with 2239 lines in 1 folder: 18 in PowerShell.

Files:

- `agent.ps1` — PowerShell, 300 lines
- `efficiency.ps1` — PowerShell, 99 lines
- `embed-server.ps1` — PowerShell, 104 lines
- `harden.ps1` — PowerShell, 228 lines
- `mcp-brief.ps1` — PowerShell, 106 lines
- `mcp-flood.ps1` — PowerShell, 111 lines
- `mcp-projects.ps1` — PowerShell, 97 lines
- `mcp-proposals.ps1` — PowerShell, 116 lines
- `mcp-tool.ps1` — PowerShell, 65 lines
- `mcp-write.ps1` — PowerShell, 102 lines
- `probe.ps1` — PowerShell, 226 lines
- `sampler.ps1` — PowerShell, 56 lines
- `scan-race.ps1` — PowerShell, 178 lines
- `serve-logged.ps1` — PowerShell, 19 lines
- `suspend.ps1` — PowerShell, 96 lines
- `update-server.ps1` — PowerShell, 72 lines
- `update-windows.ps1` — PowerShell, 48 lines
- `writer-load.ps1` — PowerShell, 216 lines

## Gotchas

- Most guest scripts run under Windows PowerShell 5.1, so they avoid PowerShell 7 syntax. `mcp-tool.ps1` reads its arguments as base64 JSON and copies the properties into a hashtable, since 5.1 has no `-AsHashtable`.
- `harden.ps1` only turns protection up. It adds no exclusion and allows no program, because what Windows then stops is the finding. `-Audit` is the one exception.
- A definitions update can report "completed with errors" and still bring current definitions. The step fails only if they are older than a day.
- If Defender is not running after two minutes, `defenderAtStart` says why.
- LSA protection set by `harden.ps1` is in force only after the next restart.
- `update-windows.ps1` runs as a scheduled task as SYSTEM, because the Windows Update Agent refuses to install from a remote session such as PowerShell Direct.
- `serve-logged.ps1` starts the server in the user's folder. From Task Scheduler the folder is `System32`, and one model server failed there with "Access is denied".
- `embed-server.ps1` casts the vectors to `double[]`. Without it, Windows PowerShell 5.1 wraps the array in an object in the JSON.
- The stand-in servers stop on a request to `/stop`, and the sampler when `stop.flag` appears or after `-MaxSeconds`.
- `update-server.ps1` looks for a CodeWiki-named zip, not the CodeLore one.
- `mcp-write.ps1` asks for only a few notes when it tests claims: a claim lasts 30 minutes, and taking all of them left a later case with nothing free.
- `agent.ps1` ends itself after an in-process script times out. The host starts a new helper.
- `scan-race.ps1` is a race: a fast guest ends the update before the late files go, and the case then fails as inconclusive. Reading a folder on Windows answers "Access is denied", not "not found".
- The size cases SC1 and SC4 send their script from `scripts/vm/test-release.ps1` as text, so they have no file here.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
- [[Vm Folder]]
