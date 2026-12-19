---
tags: [core, codewiki-files, folder]
---

# Vm Folder

> PowerShell source folder `scripts/vm` of `CodeWiki` with 24 source files, mapped at file level.

## What it does

This folder is the host side of the Hyper-V test rig. It tests the packaged Windows release in a clean virtual machine (the guest), the way a user would: install, use, update, uninstall, and also an upgrade over CodeWiki 0.10.x. `provision.ps1` builds the guest once. `provision-gpu.ps1` makes a second checkpoint that has the host's graphics driver inside. `test-release.ps1` runs the cases. `Vm.ps1` is the library of helpers they share. `record.ps1` films the guest's screen, `compare-shots.ps1` lists the pictures that changed since an earlier run, and `hunt.ps1` takes one step of a manual bug hunt. The scripts that run inside the guest are in [[Guest Folder]].

## Source

- `scripts/vm/test-release.ps1` — PowerShell, 12714 lines
- `scripts/vm/Vm.ps1` — PowerShell, 1940 lines
- `scripts/vm/provision.ps1` — PowerShell, 182 lines
- `scripts/vm/compare-shots.ps1` — PowerShell, 139 lines
- `scripts/vm/hunt.ps1` — PowerShell, 102 lines
- `scripts/vm/provision-gpu.ps1` — PowerShell, 95 lines
- `scripts/vm/record.ps1` — PowerShell, 73 lines

## How it works

### Provision

`provision.ps1` copies a Windows 11 ISO, adds an answer file so Setup asks nothing, and builds a new ISO with `oscdimg`. It creates a generation 2 VM with a fixed 1600x900 screen and no network during Setup, waits for the guest's done marker, reconnects the network, and takes the checkpoint `clean`. `provision-gpu.ps1` restores `clean`, copies in the host's graphics driver, and takes `clean-gpu`.

### A test run

`test-release.ps1` dot-sources `Vm.ps1`, restores a checkpoint, starts the guest, copies in the zip and the setup program, and runs the cases through `Test-Case`, which turns a thrown error into an error result and goes on. Each case waits on conditions; a deliberate pause is marked. It writes screenshots, `results.json`, a timing log and a recording into one report folder.

Switches shape the run: `-Only` and `-Skip` choose cases, `-Gpu` uses the graphics checkpoint, `-NoGpuSubset` runs `$NoGpuCases` on a guest without a card, and `-Hardened`, `-OldZip`, `-Plugin` and `-GuideShots` add their own cases.

Some cases need no picture. SC2 and SC3 run `guest/scan-race.ps1`: a sync reads a repository while its last files are deleted (SC2) or replaced by folders (SC3), and must end with exit 0. SC1 and SC4 build a TypeScript repository in the guest, run `codelore update`, and read time and peak memory. SC4 holds 8,000 files to 600 MB.

### After a run

`compare-shots.ps1` matches the pictures of two report folders by name, scales both small, and writes a list of those where enough pixels differ. It judges nothing: a change nobody meant is a finding until explained.

### Bug hunt

`hunt.ps1` takes one step in a guest that is already running: it runs the `-Do` action, waits for the screen to settle, saves a picture and appends a line to `hunt/steps.jsonl`.

### Recording

`record.ps1` screenshots about four times a second into `ffmpeg`.

## Items

Folder `scripts/vm`, inside [[Scripts Folder]] of [[CodeWiki (codewiki-files)]].

Holds 24 source files with 17266 lines in 2 folders: 24 in PowerShell.

Folders below:

- [[Guest Folder]] — 17 source files, 2021 lines

Files:

- `Vm.ps1` — PowerShell, 1940 lines
- `compare-shots.ps1` — PowerShell, 139 lines
- `hunt.ps1` — PowerShell, 102 lines
- `provision-gpu.ps1` — PowerShell, 95 lines
- `provision.ps1` — PowerShell, 182 lines
- `record.ps1` — PowerShell, 73 lines
- `test-release.ps1` — PowerShell, 12714 lines

## Gotchas

- Hyper-V does not checkpoint a VM that has a graphics card attached. A test restores `clean-gpu` and calls `Enable-GuestGpu` before starting the guest.
- Windows 11 builds 26100 and 26200 with a revision from 4484 to 7170 lose the desktop screen once a card is attached. `provision-gpu.ps1` updates such a guest, unless `-SkipWindowsUpdate` is given.
- The guest gets all its memory at start. `provision.ps1` checks the host's free memory first.
- Provisioning needs `oscdimg.exe` from the Windows ADK, and about 6 GB of temporary disk space.
- `-Plugin` passes only the access token of the host's Claude login to the guest, and takes it back before the run ends.
- Evidence of an earlier run in the same report folder is deleted at the start, so keep one folder per run.
- `Wait-ScreenStill` compares two frames `-StepMs` apart, so a slowly ending motion looks still early. Pass a larger `-StepMs` and `-Tolerance 0` to wait for the end.
- `-Only` adds case ER9 on its own, because it judges the Error lines of whatever ran.
- The no-card pass runs only the ids in `$NoGpuCases`, kept by hand in `scripts/vm/test-release.ps1`; add a new drawing case there. SC1 to SC4 and SN1 run only in the full pass.
- A VM1 failure that starts with RIG FAULT says the script or guest broke, not the build.
- A scan-race case that ends before the files go fails as inconclusive. Raise the fixture's size.
- `compare-shots.ps1` needs a threshold above its default for a guest with a card: the animated backdrop never stands still.
- `hunt.ps1` neither restores nor starts the guest; end a hunt with `-Stop`. `-Private` keeps an action with a login out of `steps.jsonl`.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
- [[Scripts Folder]]
