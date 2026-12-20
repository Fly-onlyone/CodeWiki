---
tags: [core, codelore-app, module]
---

# Windows Resource Module

> The Windows resources of a CodeLore program: its icon and its version information, which the file's properties and Start search read.

## What it does

Windows shows a program's icon in Explorer, the taskbar and the Start Menu, and it reads the program's name and version from a block of resources inside the `.exe`. This module puts both into a CodeLore program at build time. It is not part of the app's code: build scripts include it by path. The app, the command line program, the MCP bridge and the old-name launchers (the programs a CodeWiki 0.10 shortcut or taskbar pin still points at) all call `embed`, so all of them carry one icon and one set of names.

## Source

- `crates/codelore-app/resources/windows_resource.rs` — module `codelore_app::resources::windows_resource`

## How it works

A build script calls `embed` with the icon file, a description and the program's name. `embed` first prints `rerun-if-changed` lines for the icon, for `build.rs` and for this file, so Cargo builds again when any of them changes. If the target is not Windows (read from `CARGO_CFG_TARGET_OS`, so a cross build counts) it stops there.

On Windows it writes `<name>.rc` into the build's output folder. `resource_script` makes the text: the icon as resource 1, and a version block. The file and product version come from the crate's Cargo version, split into major, minor and patch (a part that is not a number becomes 0). The text fields name the company and product "CodeLore", the file description, the version, and the program as `<name>.exe`. The numbers for the operating system and file type are written out, since the script includes no Windows SDK header.

Then `embed_resource::compile_for` compiles the script for that one binary, with a manifest being optional. The linker puts the result into the program.

## Items

- `pub fn embed(icon: &Path, description: &str, bin: &str)` — embed the icon at `icon` as the icon with ID 1 (GPUI gives each window the icon with that ID, `load_icon` in gpui-pre-windows, so it sets the icon of the program file, the window, the taskbar and the Start Menu shortcut) and a version block that names the program `<bin>.exe` and describes it as `description`, into the crate's binary `bin` alone: one crate may build several programs. The version is the crate's. Only on a Windows target.
- `fn resource_script(icon: &Path, description: &str, original_filename: &str) -> String` — the resource script: the icon and the version block. It uses no header of the Windows SDK, so the numbers are those of `winver.h`: `VOS_NT_WINDOWS32` and `VFT_APP`.

## Depends on

- [[cw-client]] — uses `replace`

## Tested by

No test reaches this code.

## Gotchas

- The resource is linked into one binary only (`compile_for` with the program's name). A crate that builds several programs must call `embed` once for each.
- The icon has ID 1 on purpose: GPUI gives each window the icon with that ID, so the same icon sets the program file, the window, the taskbar and the Start Menu shortcut.
- The icon path is written into the script with forward slashes, because the resource compiler reads a backslash in a string as an escape.
- The script names the file as `<name>.exe`, so the legacy launchers must pass their own program names.
- The change line for this file is a relative path through `../codelore-app/resources/`, so moving the file means editing every build script that includes it.
- No test reaches this code; a broken script shows up only as a failed Windows build.

## See also

- [[_index]]
- [[codelore-app]]
