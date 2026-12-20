---
tags: [core, codelore, module]
---

# Build Module (codelore)

> Embeds the icon and the version information in the Windows program.

## What it does

This is the build script of the `codelore` command-line crate. On Windows it gives the finished program an icon and version information, so the file shows as "CodeLore command line" in file properties and task lists.

## Source

- `crates/codelore/build.rs` — module `codelore::build`

## How it works

Cargo runs `main` before it compiles the crate. The script includes the shared helper `crates/codelore-app/resources/windows_resource.rs` with a `#[path]` module. `main` builds the path to `crates/codelore-app/resources/codelore.ico` from `CARGO_MANIFEST_DIR` and calls `windows_resource::embed` with the icon, the description "CodeLore command line" and the name "codelore". The helper handles each target platform.

## Items

- `fn main()` — private function.

## Tested by

No test reaches this code.

## Gotchas

- The icon and the helper belong to the `codelore-app` crate. Moving them breaks this crate's build.
- The description and name strings are what Windows shows to users.

## See also

- [[_index]]
- [[codelore]]
