---
tags: [core, codewiki-files, folder]
---

# Vm Folder

> PowerShell source folder `scripts/vm` of `CodeWiki` with 23 source files, mapped at file level.

## What it does

This folder is the host side of the Hyper-V test rig. It tests the packaged Windows release in a clean virtual machine (the guest), the way a user would: install, use, update, uninstall. `provision.ps1` builds the guest once. `provision-gpu.ps1` makes a second checkpoint that has the host's graphics driver inside. `test-release.ps1` runs the cases. `Vm.ps1` is the library of helpers they share. `record.ps1` films the guest's screen. The scripts that run inside the guest are in [[Guest Folder]].

## Source

- `scripts/vm/test-release.ps1` — PowerShell, 11648 lines
- `scripts/vm/Vm.ps1` — PowerShell, 1940 lines
- `scripts/vm/provision.ps1` — PowerShell, 182 lines
- `scripts/vm/compare-shots.ps1` — PowerShell, 139 lines
- `scripts/vm/hunt.ps1` — PowerShell, 102 lines
- `scripts/vm/provision-gpu.ps1` — PowerShell, 95 lines
- `scripts/vm/record.ps1` — PowerShell, 73 lines

## How it works

### Provision

`provision.ps1` copies a Windows 11 ISO, adds an answer file so Setup asks nothing, and builds a new ISO with `oscdimg`. It creates a generation 2 VM with a fixed 1600x900 screen and no network during Setup, waits for the guest's done marker, reconnects the network, and takes the checkpoint `clean`. `provision-gpu.ps1` restores `clean`, copies in the host's graphics driver, and takes `clean-gpu`. Only then does it attach the card.

### A test run

`test-release.ps1` dot-sources `Vm.ps1`, restores a checkpoint, starts the guest, copies in the zip and the setup program, and runs the cases through `Test-Case`, which turns a thrown error into an error result and goes on. Each case waits on conditions (`Wait-Until`, `Wait-AppLog`); a deliberate pause uses `Hold-For` with a reason. It writes screenshots, `results.json`, a timing log and a recording into one report folder.

Switches shape the run: `-Only` and `-Skip` choose cases, `-Gpu` uses the graphics checkpoint, `-NoGpuSubset` runs `$NoGpuCases` on a guest without a card, and `-Hardened`, `-OldZip`, `-Plugin` and `-GuideShots` add their own cases.

Some cases need no picture. SC2 and SC3 run `guest/scan-race.ps1` through `Invoke-ScanRaceCase`: a sync reads a repository while its last files are deleted (SC2) or each replaced by a folder (SC3), and must end with exit 0 and no note for them. SN1 searches the demo wiki and fails when a hit's text is a diagram's source.

### Bug hunt

`hunt.ps1` takes one step in a guest that is already running: it runs the `-Do` action, waits for the screen to settle, saves a picture and appends a line to `hunt/steps.jsonl`. The action runs in a scope of its own, so a variable it sets, such as `$log`, never changes the script's own.

### Recording

`record.ps1` screenshots about four times a second into `ffmpeg` until a stop file appears.

## Items

Folder `scripts/vm`, inside [[Scripts Folder]] of [[CodeWiki (codewiki-files)]].

Holds 23 source files with 16076 lines in 2 folders: 23 in PowerShell.

Folders below:

- [[Guest Folder]] — 16 source files, 1897 lines

Files:

- `Vm.ps1` — PowerShell, 1940 lines
- `compare-shots.ps1` — PowerShell, 139 lines
- `hunt.ps1` — PowerShell, 102 lines
- `provision-gpu.ps1` — PowerShell, 95 lines
- `provision.ps1` — PowerShell, 182 lines
- `record.ps1` — PowerShell, 73 lines
- `test-release.ps1` — PowerShell, 11648 lines

## Gotchas

- Hyper-V does not checkpoint a VM that has a graphics card attached. A test restores `clean-gpu` and calls `Enable-GuestGpu` before starting the guest.
- Windows 11 builds 26100 and 26200 with a revision from 4484 to 7170 lose the desktop screen once a card is attached. `provision-gpu.ps1` updates such a guest, unless `-SkipWindowsUpdate` is given.
- The guest gets all its memory at start. `provision.ps1` checks the host's free memory first. A restored checkpoint brings back its own memory figure, so `-MemoryMb` is set after each restore.
- Provisioning needs `oscdimg.exe` from the Windows ADK, and about 6 GB of temporary disk space.
- `-Plugin` passes only the access token of the host's Claude login to the guest, and takes it back before the run ends.
- Evidence of an earlier run in the same report folder is deleted at the start, so keep one folder per run.
- `Wait-AppLog` passes its deadline to the guest as one array of arguments. Written bare, the cast `[int](...)` split into two.
- `Wait-ScreenStill` compares two frames `-StepMs` apart (150 by default), so a slowly ending motion looks still early. A caller that needs the end passes `-StepMs 1000` and `-Tolerance 0`.
- `-Only` adds case ER9 on its own, because it judges the Error lines of whatever ran.
- The no-card pass runs only the ids in `$NoGpuCases`, kept by hand at the top of `scripts/vm/test-release.ps1`; add a new drawing case there. SC2, SC3 and SN1 run only in the full pass.
- A VM1 failure that starts with RIG FAULT says the script or guest broke, not the build.
- A scan-race case that ends before the files go, or reads them first, fails as inconclusive. Raise the fixture's size at the top of `Invoke-ScanRaceCase`.
- `hunt.ps1` neither restores nor stops the guest. Start it with `-KeepRunning` and end the hunt with `-Stop`.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
- [[Scripts Folder]]
