---
tags: [core, codewiki-files, folder]
---

# Guest Folder

> PowerShell source folder `scripts/vm/guest` of `CodeWiki` with 16 source files, mapped at file level.

## What it does

These scripts run inside the Hyper-V test guest, not on the host. The host test in [[Vm Folder]] copies them in and calls them. They fall into four groups: the helper that runs guest scripts fast (`agent.ps1`), the inspectors (`probe.ps1`, `sampler.ps1`), the stand-in servers (`update-server.ps1` for GitHub's release API, `embed-server.ps1` for an embedding server, `serve-logged.ps1` to keep a real model server's output), and the setup tools (`harden.ps1` for Windows protection, `update-windows.ps1` for Windows Update). The six `mcp-*.ps1` scripts act as a coding agent that talks to the `codewiki-mcp` bridge over stdio.

## Source

- `scripts/vm/guest/agent.ps1` — PowerShell, 300 lines
- `scripts/vm/guest/harden.ps1` — PowerShell, 228 lines
- `scripts/vm/guest/probe.ps1` — PowerShell, 203 lines
- `scripts/vm/guest/scan-race.ps1` — PowerShell, 178 lines
- `scripts/vm/guest/mcp-proposals.ps1` — PowerShell, 116 lines
- `scripts/vm/guest/mcp-flood.ps1` — PowerShell, 111 lines
- `scripts/vm/guest/mcp-brief.ps1` — PowerShell, 106 lines
- `scripts/vm/guest/embed-server.ps1` — PowerShell, 104 lines
- `scripts/vm/guest/mcp-write.ps1` — PowerShell, 102 lines
- `scripts/vm/guest/efficiency.ps1` — PowerShell, 99 lines

## How it works

### Run and inspect

`agent.ps1` polls a folder for requests from the host, runs each script in a child `powershell.exe` or in a runspace of its own, and writes a `.done` file. `probe.ps1` prints one JSON document with the OS, runtime DLLs, CodeWiki processes, backend health, registry values and crash events. `sampler.ps1` writes a CSV line every few seconds with the model server's memory, CPU and GPU use.

### Race fixture

`scan-race.ps1` serves cases SC2 and SC3. It builds a Rust crate of many slow files (`src/aa_slow`, read first) and a folder of small ones (`src/zz_late`, read last), runs `codewiki init`, then `codewiki update` at log level Info. A few seconds in, while the update still reads the slow files, it deletes the late files (SC2), or puts a folder in place of each file (SC3, `-ReplaceWithFolder`). It prints `key: value` lines: exit code, whether an I/O error showed, how many files were left out, how many notes name a late file.

### Stand-ins

`update-server.ps1` answers the latest-release call, the package download and `/stop`, so self-update can be tested before a release exists. `embed-server.ps1` answers `/v1/models` and `/v1/embeddings`, with vectors made by hashing each word.

### Setup tools

`harden.ps1` runs elevated and turns protection up in named steps, each wrapped so one failure does not stop the rest, and ends with one JSON document of what is in force. `update-windows.ps1` installs the monthly Windows update and logs to a file whose last line starts with DONE or FAILED.

### Agent stand-ins

Each `mcp-*.ps1` starts the bridge, speaks JSON-RPC and prints facts as text lines. `mcp-tool.ps1` calls one tool. `mcp-flood.ps1` runs get_note_brief and submit_note over a list of notes; case VM1 starts twelve copies. `mcp-write.ps1` also checks refusals and claims. `mcp-proposals.ps1` and `mcp-projects.ps1` change a settings file, test, and put it back.

## Items

Folder `scripts/vm/guest`, inside [[Vm Folder]] of [[CodeWiki (codewiki-files)]].

Holds 16 source files with 1897 lines in 1 folder: 16 in PowerShell.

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
- `probe.ps1` — PowerShell, 203 lines
- `sampler.ps1` — PowerShell, 56 lines
- `scan-race.ps1` — PowerShell, 178 lines
- `serve-logged.ps1` — PowerShell, 19 lines
- `update-server.ps1` — PowerShell, 65 lines
- `update-windows.ps1` — PowerShell, 48 lines

## Gotchas

- Most guest scripts run under Windows PowerShell 5.1, so they avoid PowerShell 7 syntax. `mcp-tool.ps1` reads its arguments as base64 JSON and copies the properties into a hashtable, since 5.1 has no `-AsHashtable`.
- `harden.ps1` only turns protection up. It adds no exclusion and allows no program, because what Windows then stops is the finding. `-Audit` is the one exception.
- A definitions update can report "completed with errors" and still bring current definitions. The step fails only if they are older than a day.
- LSA protection set by `harden.ps1` is in force only after the next restart.
- `update-windows.ps1` runs as a scheduled task as SYSTEM, because the Windows Update Agent refuses to install from a remote session such as PowerShell Direct.
- `serve-logged.ps1` starts the server in the user's folder. From Task Scheduler the folder is `System32`, and one model server failed there with "Access is denied".
- `embed-server.ps1` casts the vectors to `double[]`. Without it, Windows PowerShell 5.1 wraps the array in an object in the JSON.
- The stand-in servers stop on a request to `/stop`, and the sampler when `stop.flag` appears or after `-MaxSeconds`.
- `mcp-write.ps1` asks for only a few notes when it tests claims: a claim lasts 30 minutes, and taking all of them left a later case with nothing free.
- `agent.ps1` ends itself after an in-process script times out, since its runspace may still run. The host starts a new helper.
- `scan-race.ps1` is a race: the update must still be reading the slow files when the late ones go. A fast guest ends the update first, and the case then fails as inconclusive. Reading a folder on Windows answers "Access is denied", not "not found".
- Not every guest case has a file here. The size cases SC1 and SC4 send their script from `scripts/vm/test-release.ps1` as text.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
- [[Vm Folder]]
