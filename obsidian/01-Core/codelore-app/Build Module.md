---
tags: [core, codelore-app, module]
---

# Build Module

> Embeds the icon and the version information in the Windows program.

## What it does

This is the build script of the app crate. On Windows it embeds the CodeLore icon and a version block into `codelore-app.exe`, so that Explorer, the taskbar, the window and the file's properties show the right icon and names. On other systems it does nothing. The real work is in `crates/codelore-app/resources/windows_resource.rs`, which this script only calls.

## Source

- `crates/codelore-app/build.rs` — module `codelore_app::build`

## How it works

Cargo runs `main` before it builds the crate. `main` declares `resources/windows_resource.rs` as a module by path, and calls its `embed` with the path of `resources/codelore.ico`, the description "CodeLore" and the program name `codelore-app`.

`embed` first prints the `rerun-if-changed` lines for the icon, for `build.rs` and for `windows_resource.rs`. Then it checks `CARGO_CFG_TARGET_OS`. This is the target system, not the system running the build, so a cross build to Windows works, and any other target returns at once.

On Windows it writes a resource script into the build's output folder and compiles it with `embed_resource::compile_for`, for the binary `codelore-app` alone. The script holds the icon as ID 1 and a version block: the version comes from the crate's Cargo version, and the original file name is `codelore-app.exe`. The linker puts the result into the program.

The same module is shared by the build scripts of other programs, so all of them carry one icon and one set of names.

## Items

- `fn main()` — private function.

## Tested by

No test reaches this code.

## Gotchas

- The resource step uses `manifest_optional`, so a missing manifest is not an error. A resource that fails to compile still stops the build, with the message "the Windows resources compile".
- The change line for `windows_resource.rs` is a path through `../codelore-app/resources/`, written so that the other crates' scripts can name it too. Move the file and every script that declares it by path must change.
- A version part that does not parse as a number becomes 0 in the numeric version, while the text version stays as Cargo gives it.

## See also

- [[_index]]
- [[codelore-app]]
