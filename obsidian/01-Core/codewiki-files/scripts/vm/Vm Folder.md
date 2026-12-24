---
tags: [core, codewiki-files, folder]
---

# Vm Folder

> PowerShell source folder `scripts/vm` of `CodeWiki` with 25 source files, mapped at file level.

## What it does

This folder is the host side of the Hyper-V test rig. It tests the packaged Windows release in a clean virtual machine (the guest), the way a user would: install, use, update, uninstall, and also an upgrade over CodeWiki 0.10.x. `provision.ps1` builds the guest once. `provision-gpu.ps1` makes a second checkpoint that has the host's graphics driver inside. `test-release.ps1` runs the cases. `Vm.ps1` is the library of helpers they share. `record.ps1` films the guest's screen, `compare-shots.ps1` lists the pictures that changed since an earlier run, and `hunt.ps1` takes one step of a manual bug hunt. The scripts that run inside the guest are in [[Guest Folder]].

## Source

- `scripts/vm/test-release.ps1` — PowerShell, 13912 lines
- `scripts/vm/Vm.ps1` — PowerShell, 2059 lines
- `scripts/vm/provision.ps1` — PowerShell, 182 lines
- `scripts/vm/compare-shots.ps1` — PowerShell, 139 lines
- `scripts/vm/hunt.ps1` — PowerShell, 102 lines
- `scripts/vm/provision-gpu.ps1` — PowerShell, 95 lines
- `scripts/vm/record.ps1` — PowerShell, 73 lines

## How it works

### Provision

`provision.ps1` builds an install ISO with an answer file, creates a generation 2 guest at 1600x900 with no network during Setup, waits for a done marker and takes the checkpoint `clean`. `provision-gpu.ps1` restores it, updates Windows if the build has a display fault, copies in the host's graphics driver, takes `clean-gpu` and checks that the guest shows a desktop with the card.

### A test run

`test-release.ps1` restores a checkpoint, copies in the zip and setup program and runs cases. Some cases need no window: `WF1` writes a small Rust workspace, makes its wiki on the command line and reads the facts in the notes. A case that throws becomes an error result. It writes screenshots, `results.json`, a timing log and a recording. `-Only`, `-Skip`, `-Gpu`, `-NoGpuSubset`, `-Hardened`, `-Plugin` and `-GuideShots` shape the run.

`-PreviousPackage` takes a CodeWiki or a CodeLore package and runs the cases that should fail on it. `-PreviousZip` installs the previous CodeLore release and lets its updater fetch the package under test. `-OldZip` serves the upgrade cases over CodeWiki.

`Vm.ps1` holds the shared helpers: keys, clicks, screenshots, waiting for a still screen, the tray, scaling and the Firewall prompt. When a window fails to show, it reports processes, log tails, Defender events and free memory.

### After a run, and a hunt

`compare-shots.ps1` lists pictures that changed since an earlier run; it judges nothing. `hunt.ps1` runs one action, saves a picture and appends a line to `steps.jsonl`. `record.ps1` films the guest at about four pictures a second through ffmpeg.

## Items

Folder `scripts/vm`, inside [[Scripts Folder]] of [[CodeWiki (codewiki-files)]].

Holds 25 source files with 18811 lines in 2 folders: 25 in PowerShell.

Folders below:

- [[Guest Folder]] — 18 source files, 2249 lines

Files:

- `Vm.ps1` — PowerShell, 2059 lines
- `compare-shots.ps1` — PowerShell, 139 lines
- `hunt.ps1` — PowerShell, 102 lines
- `provision-gpu.ps1` — PowerShell, 95 lines
- `provision.ps1` — PowerShell, 182 lines
- `record.ps1` — PowerShell, 73 lines
- `test-release.ps1` — PowerShell, 13912 lines

## Gotchas

- Hyper-V does not checkpoint a guest that has a graphics card attached, and a restore drops it.
- Windows builds 26100 and 26200 in revisions 4484 to 7170 lose the desktop with the card.
- The guest takes all its memory when it starts, so the host must have it free.
- Provisioning needs `oscdimg` and about 6 GB of temporary space.
- `-Plugin` copies only the Claude access token and takes it back.
- A run deletes the evidence of an earlier run in the same report folder.
- `-Only` adds the case that checks error reports at the end.
- `RIG FAULT` means the test rig failed, not the app.
- The default password differs between the scripts, so pass `-Password` to `hunt.ps1` to match how the guest was built.
- A scaling change needs a restart of the guest session.
- Raise the threshold of `compare-shots.ps1` for a guest with a card, whose backdrop never stands still.
- `hunt.ps1` neither restores nor starts the guest. `-Stop` shuts it down and `-Private` keeps the action out of the log.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
- [[Scripts Folder]]
