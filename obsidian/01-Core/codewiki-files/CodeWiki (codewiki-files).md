---
tags: [core, codewiki-files]
---

# CodeWiki (codewiki-files)

> PowerShell and Batch source of the repository with 40 source files, mapped at file level.

## What it does

This unit holds the PowerShell and Batch files of the repository: the packaging and install scripts under `scripts`, the measuring script `scripts/sync-scale.ps1`, and the test rig under `scripts/vm` that installs a packaged release into a clean Windows guest on Hyper-V (Microsoft's built-in virtual machine host) and keeps the evidence. The code is not Rust, so CodeLore maps it at file level only. A developer or the release process runs these scripts. The app does not use them. See [[Scripts Folder]] for the folders.

## Source

- `scripts/vm/test-release.ps1` — PowerShell, 13822 lines
- `scripts/vm/Vm.ps1` — PowerShell, 2059 lines
- `scripts/sync-scale.ps1` — PowerShell, 899 lines
- `scripts/vm/guest/agent.ps1` — PowerShell, 300 lines
- `scripts/release-notes.ps1` — PowerShell, 234 lines

## How it works

Three paths matter.

### Release notes

`release-notes.ps1` writes the Markdown of a GitHub Release from the conventional commit subjects since the previous release tag. Feat goes under New, fix and perf under Fixes, the rest in a folded list. It adds the highlights from `docs/releases`, install steps and a checksum command. From 0.11.0 it says the CodeWiki-named zip is a copy for updates from CodeWiki 0.10.x only.

### The VM test

`test-release.ps1` is the main program of the rig. It restores the guest from a checkpoint, copies the zip and setup program in, then runs numbered cases that install, use and uninstall the release, also over an install of CodeWiki 0.10.x. It saves screenshots, a recording and `results.json` under a report folder. `-Only` and `-Skip` pick cases, and a case brings the cases it builds on. `-NoGpuSubset` runs the list for a guest without a graphics card, and `-PreviousPackage` runs a 0.10.x package through the few cases written for its bugs.

SC2 and SC3 run `guest/scan-race.ps1`: a sync reads a repository while its last files are deleted or replaced by folders, and must end with exit 0. SC1 and SC4 measure the time and peak memory of `codelore update`.

`Vm.ps1` drives the guest: PowerShell Direct, a scheduled task for desktop programs, and the Hyper-V WMI provider for screenshots and input. It can also read the focused window, change the guest's display scaling, and close a Firewall prompt that would cover later cases. `guest/agent.ps1` runs the scripts the host sends.

### The scale sweep

`sync-scale.ps1` runs on the host with a release build. It generates 19 shapes of repository at growing sizes and runs the main commands on each. It fails when a measure grows more than 2.8 times for a doubling of the size, or a command fails.

## Items

Holds 40 source files with 20743 lines in 4 folders: 38 in PowerShell and 2 in Batch.

Folders:

- [[Scripts Folder]] — 40 source files, 20743 lines

## Gotchas

- The guest scripts run under Windows PowerShell 5.1. The host scripts need PowerShell 7 and the Hyper-V module.
- The agent takes a request by renaming its json file, and the host may cancel the same way, so only one side wins. A script that never started is run again the old way. A script that started is never run twice.
- Only a script that ends by timeout has its child processes killed. One that ends by itself leaves its children alone, because an uninstaller returns at once while a copy of it goes on deleting.
- There is no fixed sleep in a case. It waits for a condition with a deadline. `-Pace` multiplies every wait.
- `$NoGpuCases` is written by hand in `scripts/vm/test-release.ps1`. Add a new drawing case to it. A case that needs earlier state must be listed in `$CaseNeeds`, or an `-Only` list runs it without that state.
- A display scaling set for a case takes effect only after a restart of the guest, and must be put back.
- VM1 says RIG FAULT when the rig broke, not the release.
- `-Plugin` copies only the host's Claude token into the guest and takes it back before the run ends.
- `harden.ps1` only turns protection up and adds no exclusion, so what Windows stops is the finding.
- The rig keeps some CodeWiki names on purpose (the `CODEWIKI_*` variables, the CodeWiki-named zip, the old install folder), because the upgrade from 0.10.x is under test.
- `sync-scale.ps1` needs a release build, judges user processor time, and runs on a quiet machine. It points `CODELORE_DATA_DIR`, `APPDATA` and `LOCALAPPDATA` into its work folder and clears the `CODEWIKI_*` twins. It reads log lines by their wording, so a reworded line makes a stage vanish.

## See also

- [[_index]]
