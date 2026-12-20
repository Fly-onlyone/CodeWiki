---
tags: [core, codelore-mcp, module]
---

# Build Module (codelore-mcp)

> Embeds the icon and the version information in the Windows program.

## What it does

This is the build script of the `codelore-mcp` crate. On Windows it gives the finished program an icon and version information, so the file shows as "CodeLore MCP server" in file properties, task lists and virus scanners instead of an anonymous executable.

## Source

- `crates/codelore-mcp/build.rs` — module `codelore_mcp::build`

## How it works

Cargo runs `main` before it compiles the crate. The script pulls in the shared helper `crates/codelore-app/resources/windows_resource.rs` with a `#[path]` module, so the app and the bridge use one implementation. `main` builds the path to `crates/codelore-app/resources/codelore.ico` from `CARGO_MANIFEST_DIR` and calls `windows_resource::embed` with that icon, the description "CodeLore MCP server" and the name "codelore-mcp". The helper decides what to do on each target platform.

## Items

- `fn main()` — private function.

## Tested by

No test reaches this code.

## Gotchas

- The icon and the helper live in the `codelore-app` crate, not here. Moving or renaming them breaks this crate's build.
- The description and the name strings are what Windows shows to users; changing them changes how the program is identified.

## See also

- [[_index]]
- [[codelore-mcp]]
