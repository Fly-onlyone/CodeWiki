---
tags: [core, legacy-names, module]
---

# Build Module (legacy-names)

> Embeds CodeLore's icon and version information in each old-name program, so that a taskbar pin or a shortcut that CodeWiki 0.10 left, which starts one of them, shows CodeLore's icon.

## What it does

This is the build script of the `legacy-names` crate. A taskbar pin or shortcut that CodeWiki 0.10 left behind starts a program under an old name. Without this script that program would show a plain executable icon and no description. The script gives each of the three old-name programs CodeLore's icon and its own version information on Windows.

## Source

- `crates/legacy-names/build.rs` — module `legacy_names::build`

## How it works

Cargo runs `main` before it compiles the crate. The script includes the shared helper `crates/codelore-app/resources/windows_resource.rs` through a `#[path]` module and builds the path to `crates/codelore-app/resources/codelore.ico` from `CARGO_MANIFEST_DIR`. It then calls `windows_resource::embed` three times with the same icon, one for each program: "CodeLore command line (old name)" for `codewiki`, "CodeLore MCP server (old name)" for `codewiki-mcp`, and "CodeLore (old name)" for `codewiki-app`. The helper decides what to do on each platform.

## Items

- `fn main()` — private function.

## Tested by

No test reaches this code.

## Gotchas

- The icon and the helper belong to the `codelore-app` crate. Moving them breaks this crate's build.
- The three calls name the programs by the old file names. Adding a fourth old-name program in `Cargo.toml` needs a fourth call here, or it ships without an icon.

## See also

- [[_index]]
- [[legacy-names]]
