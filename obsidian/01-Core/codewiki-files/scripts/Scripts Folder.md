---
tags: [core, codewiki-files, folder]
---

# Scripts Folder

> PowerShell and Batch source folder `scripts` of `CodeWiki` with 40 source files, mapped at file level.

## What it does

The `scripts` folder holds the tools that build, ship and clear away CodeLore on Windows. `package.ps1` builds the release programs and packs them into a zip and a setup program. `install.ps1` and `uninstall.ps1` put CodeLore on a user's machine and remove it, with `install.cmd` and `uninstall.cmd` as double-click launchers. `release-notes.ps1` writes the text of a GitHub Release. `clean.ps1` frees the disk space that builds leave behind. `sync-scale.ps1` measures how a sync grows with the size of a repository, and `test-gpui-base.ps1` runs the tests of the vendored `gpui-base`. The test rig lives in the subfolder [[Vm Folder]].

## Source

- `scripts/sync-scale.ps1` — PowerShell, 913 lines
- `scripts/release-notes.ps1` — PowerShell, 234 lines
- `scripts/clean.ps1` — PowerShell, 181 lines
- `scripts/uninstall.ps1` — PowerShell, 145 lines
- `scripts/package.ps1` — PowerShell, 133 lines
- `scripts/install.ps1` — PowerShell, 105 lines
- `scripts/test-gpui-base.ps1` — PowerShell, 61 lines
- `scripts/install.cmd` — Batch, 15 lines
- `scripts/uninstall.cmd` — Batch, 15 lines

## How it works

### Package

`package.ps1` reads the version from the workspace `Cargo.toml`, runs `cargo build --release --locked` for `codelore`, `codelore-mcp`, `codelore-app` and `legacy-names`, and copies the three programs and the three shims of the old names (`codewiki`, `codewiki-mcp`, `codewiki-app`) with the licence files, the plugins and the install scripts into `dist`. It zips that folder, and copies the zip byte for byte under the CodeWiki name, which the updater of CodeWiki 0.10.x looks for. If `ISCC.exe` is found it builds the setup program. Debug files go to a separate `symbols` folder for Sentry, never into the zip.

### Install and uninstall

`install.ps1` stops any running copy in the target folder, copies the programs, adds the folder to the user PATH and writes a Start Menu shortcut. It needs no administrator rights. When a CodeWiki 0.10.x installation exists and no CodeLore folder does, it installs there and moves the old shortcut, start-with-Windows value and notification identity to the new names. `uninstall.ps1` stops the processes, deletes the programs first, then the PATH entry, shortcuts, start-with-Windows value and notification identity, under both names. Only `-PurgeData` deletes the index, logs and settings. The `.cmd` files run the `.ps1` files with the script policy bypassed for that one process.

### Release notes

`release-notes.ps1` sorts the commit subjects since the previous release into New, Fixes and a folded list, adds the highlights from `docs/releases`, install steps and a checksum command.

### Clean and the rest

`clean.ps1` builds the two programs the run configurations use, reads the unit hashes cargo reports, and deletes every debug artifact whose hash is not among them. `-DryRun` lists, `-All` runs `cargo clean` and removes `dist`, `-Docker` also prunes Docker's cache. `sync-scale.ps1` generates repositories of many shapes and sizes and judges the growth of each measure.

## Items

Folder `scripts`, in [[CodeWiki (codewiki-files)]].

Holds 40 source files with 20846 lines in 4 folders: 38 in PowerShell and 2 in Batch.

Folders below:

- [[Icon Folder]] — 6 source files, 234 lines
- [[Vm Folder]] — 25 source files, 18810 lines

Files:

- `clean.ps1` — PowerShell, 181 lines
- `install.cmd` — Batch, 15 lines
- `install.ps1` — PowerShell, 105 lines
- `package.ps1` — PowerShell, 133 lines
- `release-notes.ps1` — PowerShell, 234 lines
- `sync-scale.ps1` — PowerShell, 913 lines
- `test-gpui-base.ps1` — PowerShell, 61 lines
- `uninstall.cmd` — Batch, 15 lines
- `uninstall.ps1` — PowerShell, 145 lines

## Gotchas

- `uninstall.ps1` and `uninstall.cmd` cannot delete themselves, so the folder stays. The script says so.
- Uninstall is safe to run twice: each step removes only what is there, so a second run finishes an interrupted one. Wikis inside repositories are never touched.
- Debug builds in `CodeLore-Dev` and `CodeWiki-Dev` folders, and the `CodeWiki-release` folder with the release keys, are never touched by the uninstaller. `-PurgeData` does delete the folders CodeWiki 0.10.x used.
- Without `ISCC.exe`, `package.ps1` still builds the zip and only prints a line. A release job needs the setup program, so it fails later.
- `package.ps1` sets the release profile to keep line tables and not strip, so the PDB files exist. A plain `cargo build --release` writes none.
- If either build in `clean.ps1` fails, nothing is deleted. `-All` with `-DryRun` is refused.
- `clean.ps1` also deletes Proton Drive "Name clash" copies in the build folders, because rustc picks them over the real file and linking breaks.
- The install shortcut sets the working folder to the install folder, not the profile, so the app never indexes the profile by accident.
- `release-notes.ps1` differs for versions below 0.4.0 in how it describes data removal on uninstall, and names the CodeWiki-named zip only from 0.11.0.
- `sync-scale.ps1` needs a release build and a quiet machine. It judges user processor time, shows small measures in brackets without judging them, and reads the program's log lines by their wording, so a reworded line makes a stage vanish from its table. Its folder is deleted unless `-Keep` is given.
- `test-gpui-base.ps1` edits a manifest and a source file for one run and puts them back at the end, also after a failure.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
