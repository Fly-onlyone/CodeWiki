---
tags: [core, codewiki-files]
---

# CodeWiki (codewiki-files)

> PowerShell and Batch source of the repository with 40 source files, mapped at file level.

## What it does

This unit holds the PowerShell and Batch files of the repository: the packaging and install scripts under `scripts`, the measuring script `scripts/sync-scale.ps1`, and the test rig under `scripts/vm` that installs a packaged release into a clean Windows guest on Hyper-V (Microsoft's built-in virtual machine host) and keeps the evidence. The code is not Rust, so CodeLore maps it at file level only. A developer or the release process runs these scripts. The app does not use them. See [[Scripts Folder]] for the folders.

## Source

- `scripts/vm/test-release.ps1` — PowerShell, 13912 lines
- `scripts/vm/Vm.ps1` — PowerShell, 2059 lines
- `scripts/sync-scale.ps1` — PowerShell, 913 lines
- `scripts/vm/guest/agent.ps1` — PowerShell, 300 lines
- `scripts/release-notes.ps1` — PowerShell, 234 lines

## How it works

### Release notes

`release-notes.ps1` writes the Markdown of a GitHub Release from conventional commits since the release before. `feat` goes under New, `fix` and `perf` under Fixes, the rest into a folded list. Highlights come from `docs/releases`. From 0.11.0 it also names the CodeWiki zip, a copy kept only for updates from 0.10.x.

### The VM test

`test-release.ps1` restores a checkpoint, copies in the zip and setup program, and runs numbered cases. It keeps screenshots, a recording and `results.json`. `-Only` and `-Skip` pick cases.

- `-PreviousPackage` runs cases for the last release's bugs. Which cases depends on whether the package has the old CodeWiki name or the CodeLore name.
- `-PreviousZip` lets the previous CodeLore release update itself to the package under test.
- Other cases cover scans racing with deletes, time and memory, many note writers at once, a worktree inside the repository, and the facts in the notes of a Rust workspace (`WF1`).

`Vm.ps1` drives the guest through PowerShell Direct, a helper process (`guest/agent.ps1`) or a scheduled task, and Hyper-V for screenshots and input.

### The scale sweep

`sync-scale.ps1` generates 20 shapes of repository at growing sizes. It fails when a time, a memory peak or a logged sync stage grows more than 2.8 times per doubling, or a command fails.

## Items

Holds 40 source files with 20847 lines in 4 folders: 38 in PowerShell and 2 in Batch.

Folders:

- [[Scripts Folder]] — 40 source files, 20847 lines

## Gotchas

- The guest runs Windows PowerShell 5.1; the host needs PowerShell 7 and the Hyper-V module.
- The agent takes a request by renaming its file, so only one side wins. A started script is never run twice.
- Only a script that timed out has its child processes killed.
- Waits poll for a state instead of sleeping a fixed time. `-Pace` stretches the deliberate pauses.
- The lists of cases that need no graphics card, and of what each case needs, are kept by hand.
- A display scaling change needs a restart and is put back.
- `-Plugin` copies only the Claude access token and takes it back.
- `harden.ps1` only turns protection up and adds no exclusion.
- The rig keeps some CodeWiki names on purpose.
- The sweep needs a release build and a quiet machine. It points the data and settings folders into its own work folder, so an installed app is not touched. It reads stage times from log lines by their wording.

## See also

- [[_index]]
