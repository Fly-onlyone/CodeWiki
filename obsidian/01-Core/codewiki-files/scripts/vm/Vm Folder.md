---
tags: [core, codewiki-files, folder]
---

# Vm Folder

> PowerShell source folder `scripts/vm` of `CodeWiki` with 23 source files, mapped at file level.

## What it does

This folder is the host side of the Hyper-V test rig. It tests the packaged Windows release in a clean virtual machine (the guest), the way a user would: install, use, update, uninstall. `provision.ps1` builds the guest once. `provision-gpu.ps1` makes a second checkpoint that has the host's graphics driver inside. `test-release.ps1` runs the cases. `Vm.ps1` is the library of helpers they share. `record.ps1` films the guest's screen. The scripts that run inside the guest are in [[Guest Folder]].

## Source

- `scripts/vm/test-release.ps1` — PowerShell, 11636 lines
- `scripts/vm/Vm.ps1` — PowerShell, 1935 lines
- `scripts/vm/provision.ps1` — PowerShell, 182 lines
- `scripts/vm/compare-shots.ps1` — PowerShell, 139 lines
- `scripts/vm/hunt.ps1` — PowerShell, 102 lines
- `scripts/vm/provision-gpu.ps1` — PowerShell, 95 lines
- `scripts/vm/record.ps1` — PowerShell, 73 lines

## How it works

### Provision

`provision.ps1` copies a Windows 11 ISO, adds an answer file (`autounattend.xml`) so Setup asks nothing, and builds a new ISO with `oscdimg`. It creates a generation 2 VM with a fixed 1600x900 screen and no network during Setup, waits for the guest's done marker, reconnects the network, and takes the checkpoint `clean`. `provision-gpu.ps1` restores `clean`, updates Windows if needed, copies in the host's graphics driver, and takes `clean-gpu`. Only then does it attach the card.

### A test run

`test-release.ps1` dot-sources `Vm.ps1`, restores a checkpoint, starts the guest, copies in the zip and the setup program, and runs the cases through `Test-Case`, which turns a thrown error into an error result and goes on. Each case waits on conditions (`Wait-Until`, `Wait-AppLog`); a deliberate pause uses `Hold-For` with a reason. It writes screenshots, `results.json`, a timing log and a recording into one report folder.

Switches shape the run: `-Only` and `-Skip` choose cases, `-Gpu` uses the graphics checkpoint, `-NoGpuSubset` runs `$NoGpuCases` on a guest without a card, `-Hardened` applies Windows' strictest protection, `-OldZip` tests self-update, `-Plugin` tests the Claude Code plugin, and `-GuideShots` photographs the app for the guide (GS cases, among them the graph, the editor and the theme menu).

Fast events are caught with `Save-ShotBurst`: frames until a condition holds, then a tail, joined in a contact sheet. Its `-OnHit` block runs when the condition is first seen; RV1 takes the guide's toast picture there. `Save-MidwayBurst` sends keys after the first frame and returns the first frame a second or more after them; MT2 takes its midway pictures from it. E3 lists every picture it took.

The motion cases MT1 to MT5 set `CODEWIKI_MOTION_SCALE`: 24 for MT1 and MT2, 8 for the rest.

### Recording

`record.ps1` screenshots about four times a second into `ffmpeg` until a stop file appears.

## Items

Folder `scripts/vm`, inside [[Scripts Folder]] of [[CodeWiki (codewiki-files)]].

Holds 23 source files with 16059 lines in 2 folders: 23 in PowerShell.

Folders below:

- [[Guest Folder]] — 16 source files, 1897 lines

Files:

- `Vm.ps1` — PowerShell, 1935 lines
- `compare-shots.ps1` — PowerShell, 139 lines
- `hunt.ps1` — PowerShell, 102 lines
- `provision-gpu.ps1` — PowerShell, 95 lines
- `provision.ps1` — PowerShell, 182 lines
- `record.ps1` — PowerShell, 73 lines
- `test-release.ps1` — PowerShell, 11636 lines

## Gotchas

- Hyper-V does not checkpoint a VM that has a graphics card attached, so the card is never in a checkpoint. A test restores `clean-gpu` and calls `Enable-GuestGpu` before starting the guest.
- Windows 11 builds 26100 and 26200 with a revision from 4484 to 7170 lose the desktop screen once a card is attached. `provision-gpu.ps1` updates such a guest, unless `-SkipWindowsUpdate` is given.
- The guest gets all its memory at start. `provision.ps1` checks the host's free memory first. A restored checkpoint brings back its own memory figure, so `-MemoryMb` is set after each restore.
- The guest password is kept to letters, digits, dot, dash and underscore, because it is typed into answer-file commands.
- Provisioning needs `oscdimg.exe` from the Windows ADK, and about 6 GB of temporary disk space.
- A running recording repeats the last picture while the VM is off, so one file covers a restart.
- `-Plugin` passes only the access token of the host's Claude login to the guest. `Copy-ClaudeLogin` says what is handed over. The token is taken back before the run ends.
- Evidence of an earlier run in the same report folder is deleted at the start, so keep one folder per run.
- `Wait-AppLog` passes its deadline to the guest as one array of arguments. Written bare, the cast `[int](...)` split into two arguments.
- `-Only` adds case ER9 on its own, because it judges the Error lines of whatever ran.
- The no-card pass runs only the ids in `$NoGpuCases`, kept by hand at the top of `scripts/vm/test-release.ps1`; add a new drawing case there. A case outside the list is not run in that pass.
- A VM1 failure that starts with RIG FAULT says the script or guest broke, not the build.
- `Reset-GuestSidebarFolders` forgets the sidebar's open folders before HV1.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
- [[Scripts Folder]]
