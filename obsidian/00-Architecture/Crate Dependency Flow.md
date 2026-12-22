---
tags: [architecture, flow]
---

# Crate Dependency Flow

> How the 19 packages of the repository depend on each other, from entry points down to shared foundations.

## Source

- `crates/cl-client/Cargo.toml` — declares dependencies
- `crates/cl-core/Cargo.toml` — declares dependencies
- `crates/cl-embed/Cargo.toml` — declares dependencies
- `crates/cl-graph/Cargo.toml` — declares dependencies
- `crates/cl-illustrate/Cargo.toml` — declares dependencies
- `crates/cl-index/Cargo.toml` — declares dependencies
- `crates/cl-mermaid/Cargo.toml` — declares dependencies
- `crates/cl-parse/Cargo.toml` — declares dependencies
- `crates/cl-server/Cargo.toml` — declares dependencies
- `crates/cl-telemetry/Cargo.toml` — declares dependencies
- `crates/cl-update/Cargo.toml` — declares dependencies
- `crates/cl-vault/Cargo.toml` — declares dependencies
- `crates/cl-wiki/Cargo.toml` — declares dependencies
- `crates/codelore-app/Cargo.toml` — declares dependencies
- `crates/codelore-mcp/Cargo.toml` — declares dependencies
- `crates/codelore/Cargo.toml` — declares dependencies
- `crates/legacy-names/Cargo.toml` — declares dependencies
- `crates/openui-lang/Cargo.toml` — declares dependencies

## How it works

```mermaid
flowchart LR
    n0[cl-client]
    n1[cl-core]
    n2[cl-embed]
    n3[cl-graph]
    n4[cl-illustrate]
    n5[cl-index]
    n6[cl-mermaid]
    n7[cl-parse]
    n8[cl-server]
    n9[cl-telemetry]
    n10[cl-update]
    n11[cl-vault]
    n12[cl-wiki]
    n13[codelore-app]
    n14[codelore-mcp]
    n15[codelore]
    n16[legacy-names]
    n17[openui-lang]
    n18[CodeWiki]
    n0 --> n1
    n2 --> n1
    n3 --> n1
    n4 --> n17
    n5 --> n1
    n5 --> n7
    n7 --> n1
    n8 --> n1
    n8 --> n2
    n8 --> n4
    n8 --> n5
    n8 --> n9
    n8 --> n11
    n8 --> n12
    n9 --> n1
    n10 --> n1
    n11 --> n1
    n12 --> n1
    n12 --> n2
    n12 --> n3
    n12 --> n4
    n12 --> n5
    n12 --> n7
    n12 --> n11
    n13 --> n0
    n13 --> n1
    n13 --> n4
    n13 --> n6
    n13 --> n9
    n13 --> n10
    n13 --> n17
    n14 --> n0
    n14 --> n1
    n14 --> n9
    n15 --> n0
    n15 --> n1
    n15 --> n5
    n15 --> n8
    n15 --> n9
    n15 --> n11
    n15 --> n12
```

The workspace has three layers.

The top layer holds the programs. [[codelore]] is the command line and the backend server. [[codelore-app]] is the Windows desktop app. [[codelore-mcp]] is a stdio bridge between coding agents and the backend. [[legacy-names]] builds three small programs under the old CodeWiki names, which start the CodeLore program of the same role. Nothing depends on them.

The middle layer holds the engine. [[cl-server]] is the HTTP API of the backend. [[cl-wiki]] is the generation pipeline. It uses [[cl-parse]] to read source, [[cl-index]] to keep the SQLite index, [[cl-vault]] for the note files, [[cl-graph]] for graphs, [[cl-embed]] for semantic search and [[cl-illustrate]] for note pictures.

The bottom layer is [[cl-core]]: shared identifiers, hashing, configuration and errors. Thirteen crates use it. [[cl-mermaid]] and [[openui-lang]] have no workspace dependencies.

The app's UI comes from crates.io, so the diagram shows no arrow to it. `crates/codelore-app/Cargo.toml` pins `gpui-kit` to exactly 1.0.0, which runs on Zed's published GPUI 0.3.0, and takes `gpui-mui` 0.3.1, the Material UI port, which `crates/codelore-app/src/mui.rs` re-exports as `crate::mui`.

The app and the MCP bridge do not link the engine. Both reach the backend through [[cl-client]]. [[cl-telemetry]] gives the programs and the server opt-in error reports. The app also uses [[cl-update]] for self-update, [[cl-mermaid]] for diagrams and [[openui-lang]] for model-written UI, which [[cl-illustrate]] uses too.

The diagram leaves out dev-dependencies and build-dependencies. The app, `codelore`, `codelore-mcp` and `legacy-names` each use `embed-resource` in a build script to give their Windows programs an icon. The last three read that icon and a helper from the app's `resources` folder by path, so they depend on that folder without depending on the crate.

## Depends on

- [[cl-client]] — used by 3 other packages
- [[cl-core]] — used by 13 other packages
- [[cl-embed]] — used by 2 other packages
- [[cl-graph]] — used by 1 other package
- [[cl-illustrate]] — used by 3 other packages
- [[cl-index]] — used by 3 other packages
- [[cl-mermaid]] — used by 1 other package
- [[cl-parse]] — used by 2 other packages
- [[cl-server]] — used by 1 other package
- [[cl-telemetry]] — used by 4 other packages
- [[cl-update]] — used by 1 other package
- [[cl-vault]] — used by 3 other packages
- [[cl-wiki]] — used by 2 other packages
- [[codelore-app]] — used by 0 other packages
- [[codelore-mcp]] — used by 0 other packages
- [[codelore]] — used by 0 other packages
- [[legacy-names]] — used by 0 other packages
- [[openui-lang]] — used by 2 other packages
- [[CodeWiki]] — used by 0 other packages

## Gotchas

- Keep the arrows pointing down. The app must not depend on the engine crates. It goes through [[cl-client]] over HTTP, and takes [[cl-core]] only for paths and log files.
- [[cl-core]] is the base of most crates. A change to it rebuilds nearly the whole workspace.
- [[cl-vault]] depends on [[cl-core]] alone among the workspace crates. Do not add an engine crate to it.
- [[openui-lang]] has no dependencies on purpose. Do not add a UI dependency to it.
- A change to the controls or the motion is made in the `gpui-mui` or `gpui-kinetic` repository and released there. The app takes it by raising the `gpui-mui` version. A weekly check keeps one issue open while crates.io holds a newer `gpui-kit`, `gpui-mui` or `gpui-kinetic` than the lock file. See [[From Push to Release]].
- The workspace needs Rust 1.100, because GPUI 0.3.0 calls `str::trim_prefix`.
- The root `Cargo.toml` patches `gpui-base` to `vendor/gpui-base`: version 1.0.0 plus a few additions. Drop or re-patch it when `gpui-kit` is bumped.
- A dependency with both a path and a version must keep that version equal to the target crate's own (0.11.0 now). Raise them together.
- [[cl-mermaid]] has one dependency, `merman`, with default features off on purpose: they pull in the EPL-2.0 ELK layout.
- The icon build scripts of `codelore`, `codelore-mcp` and `legacy-names` break if `crates/codelore-app/resources` moves.
- [[legacy-names]] is not published. Its three program names are the ones an installed CodeWiki 0.10 knows, so do not rename them.
- `windows` and `windows-sys` are 0.101 across the app, [[cl-core]], [[cl-client]] and [[cl-vault]]; keep them in line.

## See also

- [[_index]]
