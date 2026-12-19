---
tags: [core, codewiki-files]
---

# CodeWiki (codewiki-files)

> PowerShell and Batch source of the repository with 32 source files, mapped at file level.

## What it does

This unit holds the PowerShell and Batch files of the repository: the packaging and install scripts under `scripts`, the measuring script `scripts/sync-scale.ps1`, and the test rig under `scripts/vm` that installs a packaged release into a clean Windows guest on Hyper-V (Microsoft's built-in virtual machine host) and keeps the evidence. The code is not Rust, so CodeWiki maps it at file level only. A developer or the release process runs these scripts. The app does not use them. See [[Scripts Folder]] for the folders.

## Source

- `scripts/vm/test-release.ps1` — PowerShell, 11692 lines
- `scripts/vm/Vm.ps1` — PowerShell, 1940 lines
- `scripts/sync-scale.ps1` — PowerShell, 894 lines
- `scripts/vm/guest/agent.ps1` — PowerShell, 300 lines
- `scripts/vm/guest/harden.ps1` — PowerShell, 228 lines

## How it works

Three paths matter.

### Release notes

`release-notes.ps1` writes the Markdown of a GitHub Release from the conventional commit subjects since the previous release tag. Feat goes under New, fix and perf under Fixes, the rest in a folded list. It adds the highlights from the version's file under `docs/releases`, install steps and a checksum command.

### The VM test

`test-release.ps1` is the main program of the rig. It restores the guest from a checkpoint, copies the zip and setup program in, then runs numbered cases that install, use and uninstall the release. It saves screenshots, a recording and `results.json` under a report folder. Switches pick the checkpoint and extras such as a graphics card or Windows hardening.

SC2 and SC3 run `guest/scan-race.ps1`: a sync reads a repository while its last files are deleted or replaced by folders, and must end with exit 0. SC1 and SC4 measure the time and peak memory of `codewiki update` on a large TypeScript repository. SN1 fails when a search hit is a diagram's source.

`Vm.ps1` drives the guest: PowerShell Direct, a scheduled task for desktop programs, and the Hyper-V WMI provider for screenshots and input. `guest/agent.ps1` runs the scripts the host sends.

### The scale sweep

`sync-scale.ps1` runs on the host with a release build. It generates 19 shapes of repository at growing sizes (`-List` prints them), and `Get-Lower` spreads the two lower files each file imports over all lower files. On each shape it runs `init`, `update`, `update` after one change, `tests`, `impacted-tests` and `check`, and records processor time, peak memory and stage times. It fails when a measure or stage grows more than 2.8 times for a doubling of the size, when the first sync scans twice, or when a command fails. A shape over the limit is measured again, and the lower value counts.

## Items

Holds 32 source files with 17790 lines in 3 folders: 30 in PowerShell and 2 in Batch.

Folders:

- [[Scripts Folder]] — 32 source files, 17790 lines

## Gotchas

- The guest scripts run under Windows PowerShell 5.1. The host scripts need PowerShell 7 and the Hyper-V module.
- The agent takes a request by renaming its json file, and the host may cancel the same way, so only one side wins. A script that never started is run again the old way. A script that started is never run twice. `-NoGuestAgent` skips the helper.
- Only a script that ends by timeout has its child processes killed. One that ends by itself leaves its children alone, because an uninstaller returns at once while a copy of it goes on deleting.
- There is no fixed sleep in a case. It waits for a condition (`Wait-Until`) with a deadline. A deliberate pause uses `Hold-For` with a stated reason. `-Pace` multiplies every wait.
- The motion cases (MT1 to MT5) stretch motion with `CODEWIKI_MOTION_SCALE`. `Wait-ScreenStill` compares two frames 150 ms apart, so a slow end of a motion looks still.
- `$NoGpuCases` is written by hand in `scripts/vm/test-release.ps1`. Add a new drawing case to it. The size cases SC1 and SC4 are for the full pass only.
- `-Skip` takes wildcards, and `-Only` adds case ER9, which judges the Error lines of whatever ran.
- VM1 says RIG FAULT when the rig broke, not the release.
- `-Plugin` copies only the host's Claude token into the guest and takes it back before the run ends.
- `sync-scale.ps1` needs a release build: a debug build is several times slower and proves little. It judges user processor time, since wall time on fresh files varies with the antivirus. Small measures are shown in brackets and not judged. Run it on a quiet machine. It reads the program's log lines by their wording, so a reworded line makes a stage vanish from its table. Its work folder is deleted unless `-Keep` is given.

## See also

- [[_index]]
