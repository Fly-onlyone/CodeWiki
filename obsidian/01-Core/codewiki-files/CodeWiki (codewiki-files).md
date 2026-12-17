---
tags: [core, codewiki-files]
---

# CodeWiki (codewiki-files)

> PowerShell and Batch source of the repository with 29 source files, mapped at file level.

## What it does

This unit holds the PowerShell and Batch files of the repository: the packaging and install scripts under `scripts`, and the test rig under `scripts/vm` that installs a packaged release into a clean Windows guest on Hyper-V (Microsoft's built-in virtual machine host) and keeps the evidence. The code is not Rust, so CodeWiki maps it at file level only. A developer or the release process runs these scripts. The app does not use them. See [[Scripts Folder]] for the folders.

## Source

- `scripts/vm/test-release.ps1` — PowerShell, 11065 lines
- `scripts/vm/Vm.ps1` — PowerShell, 1935 lines
- `scripts/vm/guest/agent.ps1` — PowerShell, 300 lines
- `scripts/vm/guest/harden.ps1` — PowerShell, 228 lines
- `scripts/release-notes.ps1` — PowerShell, 221 lines

## How it works

Two paths matter.

### Release notes

`release-notes.ps1` writes the Markdown of a GitHub Release. It reads the conventional commit subjects since the previous release tag with `git log`. Feat goes under New, fix and perf under Fixes, and every other commit in a folded list. It adds the highlights from the version's file under `docs/releases`, install steps and a checksum command. Without `-Tag` it previews HEAD.

### The VM test

`test-release.ps1` is the main program of the rig. It restores the guest from a checkpoint, copies the zip and setup program in, then runs numbered cases (such as A1, C1, IS1 to IS8) that install, use and uninstall the release. It saves screenshots, a recording and `results.json` under a report folder. Switches pick the checkpoint and the extras: a graphics card, Windows hardening, self-update, the Claude Code plugin and the guide's pictures.

With `-Hardened`, case S1 runs `guest/harden.ps1`, again after a restart if Defender was down, and with Microsoft's offline package if the definitions did not come. S2, S3 and SX then report a pass only as a note.

Short events are caught by `Save-ShotBurst`: a screenshot every fraction of a second until a condition holds, then a tail. Its `-OnHit` block runs the moment the condition is first seen; RV1 takes the guide's toast picture there, as a burst frame missed the toast twice. `Save-GuideBurstFrame` keeps the burst frame taken at the hit. IS4 films the setup wizard's progress as a burst, and the wizard's guide picture is cropped to its own frame, read in the guest from the desktop window manager.

`Vm.ps1` drives the guest: PowerShell Direct, a scheduled task for desktop programs, and the Hyper-V WMI provider for screenshots and input. `guest/agent.ps1` runs the scripts the host sends; `guest/probe.ps1` prints what the machine has.

## Items

Holds 29 source files with 15981 lines in 3 folders: 27 in PowerShell and 2 in Batch.

Folders:

- [[Scripts Folder]] — 29 source files, 15981 lines

## Gotchas

- The guest scripts run under Windows PowerShell 5.1. The host scripts need PowerShell 7 and the Hyper-V module.
- The agent takes a request by renaming its json file, and the host may cancel the same way, so only one side wins. A script that never started is run again the old way. A script that started is never run twice. `-NoGuestAgent` skips the helper.
- Only a script that ends by timeout has its child processes killed. One that ends by itself leaves its children alone, because an uninstaller returns at once while a copy of it goes on deleting.
- The rig decides only what a program can decide, such as exit codes, files and processes. Whether a page looks right is for whoever reads the screenshots.
- There is no fixed sleep in a case. It waits for a condition (`Wait-Until`), with a deadline. A deliberate pause uses `Hold-For` with a stated reason. `-Pace` multiplies every wait.
- The motion cases (MT1 to MT5) stretch motion with `CODEWIKI_MOTION_SCALE`: 24 for MT1 and MT2, 8 for the rest.
- Without a graphics card a page lays out slowly: Z1 waits for the screen to stand still. A single shot after a key can come seconds late, hence `Save-MidwayBurst`.
- An all-black screenshot means the guest's screen slept. `Shot` wakes it and takes it again.
- `Wait-AppLog` gives the guest its deadline in one array of arguments. Written bare, the cast `[int](...)` became two arguments.
- `$NoGpuCases` is written by hand in `scripts/vm/test-release.ps1`. Add a new drawing case to it.
- `-Skip` takes wildcards, and `-Only` adds case ER9, which judges the Error lines of whatever ran.
- VM1 says RIG FAULT when the rig broke, not the release.
- `-Plugin` copies only the host's Claude token into the guest and takes it back before the run ends.

## See also

- [[_index]]
