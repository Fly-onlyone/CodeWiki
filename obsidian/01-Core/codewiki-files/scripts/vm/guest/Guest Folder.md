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

`agent.ps1` polls a folder for requests from the host, runs each script in a child `powershell.exe` or in a runspace of its own, and writes a `.done` file. `probe.ps1` prints one JSON document with the OS, runtime DLLs, PATH, shortcut, CodeWiki processes, backend health, registry values and crash events. `sampler.ps1` writes a CSV line every few seconds with the model server's memory, CPU, free memory and GPU use, tagged with the phase in `phase.txt`.

### Stand-ins

`update-server.ps1` listens on a local port and answers the latest-release call, the package download and `/stop`, so self-update can be tested before a release exists. `embed-server.ps1` answers `/v1/models` and `/v1/embeddings`; its vectors come from hashing each word, so texts that share words lie close together. Both log every request.

### Setup tools

`harden.ps1` runs elevated and turns protection up in named steps, each wrapped so one failure does not stop the rest. It waits up to two minutes for Defender, fetches definitions (up to three rounds, and with `-Offline` the offline package as a fourth source), sets scanning, cloud protection, network protection, controlled folder access, attack surface reduction rules, UAC, SmartScreen, the firewall and LSA protection, and ends with one JSON document of what is in force and which steps failed. With `-Audit` and rule GUIDs it only moves those rules from block to audit. `update-windows.ps1` installs the monthly Windows update and logs to a file whose last line starts with DONE or FAILED.

### Agent stand-ins

Each `mcp-*.ps1` starts the bridge, speaks JSON-RPC and prints facts as text lines. `mcp-tool.ps1` calls one tool. `mcp-flood.ps1` runs get_note_brief and submit_note over a list of notes; case VM1 starts twelve copies at once. `mcp-write.ps1` also checks refusals and claims. `mcp-proposals.ps1` and `mcp-projects.ps1` change a settings file, test, and put it back.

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

- Most guest scripts run under Windows PowerShell 5.1, so they avoid PowerShell 7 syntax. `mcp-tool.ps1` reads its arguments as base64 JSON and copies the parsed object's properties into a hashtable, since 5.1 has no `-AsHashtable`.
- `harden.ps1` only turns protection up. It adds no exclusion and allows no program, because what Windows then stops is the finding. `-Audit` is the one exception, used after a run has recorded that a rule stops CodeWiki's programs.
- A definitions update can report "completed with errors" from every source and still bring current definitions. The step fails only if the definitions are older than a day.
- LSA protection set by `harden.ps1` is in force only after the next restart of Windows.
- `update-windows.ps1` runs as a scheduled task as SYSTEM, because the Windows Update Agent refuses to download or install from a remote session such as PowerShell Direct.
- `serve-logged.ps1` starts the server in the user's folder. From Task Scheduler the folder is `System32`, and one model server failed there with "Access is denied".
- `embed-server.ps1` casts the vectors to `double[]`. Without the cast, Windows PowerShell 5.1 wraps the array in an object in the JSON.
- The stand-in servers stop on a request to `/stop`, and the sampler stops when `stop.flag` appears or after `-MaxSeconds`.
- `mcp-write.ps1` asks for only a few notes when it tests claims. A claim lasts 30 minutes, and an earlier version that took all of them left a later case with nothing free.
- `agent.ps1` ends itself after an in-process script times out, since its runspace may still run. The host starts a new helper.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
- [[Vm Folder]]
