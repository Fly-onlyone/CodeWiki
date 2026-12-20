---
tags: [core, codewiki-files, folder]
---

# Icon Folder

> PowerShell source folder `scripts/icon` of `CodeWiki` with 6 source files, mapped at file level.

## What it does

This folder holds the PowerShell scripts that build the CodeLore icon from scratch. A Python script, `scripts/icon/gen_commands.py`, writes the drawing steps. Then the scripts draw a 1024 px master with the PhotoCraft command line tool, cut it into frames, pack the frames into `codelore.ico`, and make a preview sheet. A developer runs `scripts/icon/build-all.ps1` when the icon changes. The result lands in `target/icon` and is copied by hand into the app's resources.

## Source

- `scripts/icon/ico-sheet.ps1` — PowerShell, 61 lines
- `scripts/icon/make-wizard.ps1` — PowerShell, 55 lines
- `scripts/icon/build-all.ps1` — PowerShell, 33 lines
- `scripts/icon/make-frames.ps1` — PowerShell, 33 lines
- `scripts/icon/make-ico.ps1` — PowerShell, 28 lines
- `scripts/icon/build-icon.ps1` — PowerShell, 24 lines

## How it works

`build-all.ps1` is the entry point and runs the others in order, stopping when a step fails:

1. `gen_commands.py` rewrites the step files. There are two arts: the full art for frames of 40 px and up, and a plainer small art for 16 to 32 px, so the icon still reads when tiny.
2. `build-icon.ps1` plays each step file through `photocraft-cli.exe` and writes a 1024 px PNG and a `.pcraft` master for each art.
3. `make-frames.ps1` scales the masters down to 16, 20, 24, 32, 40, 48, 64 and 256 px with bicubic scaling, taking the small art for the small sizes, and writes `frames/frames.json`.
4. `make-ico.ps1` packs the frames into `codelore.ico` as PNG entries. A 256 px frame is stored with width and height 0, as the ICO format says.
5. `build-all.ps1` itself also writes `codelore.png` (at the size of the app's current logo) and `codelore-256.png`.
6. `ico-sheet.ps1` reads the ICO back, checks every frame, loads it as a Windows icon at 16, 32 and 256 px, and draws a preview on dark and light backgrounds.

Each script takes `-Out`, which defaults to `target/icon`; the build scripts also take `-Full` and `-Small`, the names of the two arts.

## Items

Folder `scripts/icon`, inside [[Scripts Folder]] of [[CodeWiki (codewiki-files)]].

Holds 6 source files with 234 lines in 1 folder: 6 in PowerShell.

Files:

- `build-all.ps1` — PowerShell, 33 lines
- `build-icon.ps1` — PowerShell, 24 lines
- `ico-sheet.ps1` — PowerShell, 61 lines
- `make-frames.ps1` — PowerShell, 33 lines
- `make-ico.ps1` — PowerShell, 28 lines
- `make-wizard.ps1` — PowerShell, 55 lines

## Gotchas

- `build-icon.ps1` needs PhotoCraft installed at a fixed path under `C:\Program Files\ArtCraft`, and `build-all.ps1` needs `python` on the path.
- If the small art's step file is missing, every frame uses the full art. That is a fallback, not an error.
- Nothing copies the result into the product. Copy `codelore.ico` and `codelore.png` over `crates/codelore-app/resources/` and `codelore-256.png` over `plugins/codex/assets/codelore.png` yourself.
- `build-all.ps1` reads the current `crates/codelore-app/resources/codelore.png` to learn the logo size, so that file must exist.
- Windows PowerShell 5.1 and PowerShell before 7.3 drop quotes in arguments to native programs; `build-icon.ps1` escapes them for those versions.
- `ico-sheet.ps1` throws if a frame's real width differs from the size the ICO header claims.

## See also

- [[_index]]
- [[CodeWiki (codewiki-files)]]
- [[Scripts Folder]]
