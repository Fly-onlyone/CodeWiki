---
tags: [architecture, flow]
---

# Crate Dependency Flow

> How the 18 packages of the repository depend on each other, from entry points down to shared foundations.

## Source

- `crates/codewiki-app/Cargo.toml` — declares dependencies
- `crates/codewiki-mcp/Cargo.toml` — declares dependencies
- `crates/codewiki/Cargo.toml` — declares dependencies
- `crates/cw-client/Cargo.toml` — declares dependencies
- `crates/cw-core/Cargo.toml` — declares dependencies
- `crates/cw-embed/Cargo.toml` — declares dependencies
- `crates/cw-graph/Cargo.toml` — declares dependencies
- `crates/cw-illustrate/Cargo.toml` — declares dependencies
- `crates/cw-index/Cargo.toml` — declares dependencies
- `crates/cw-mermaid/Cargo.toml` — declares dependencies
- `crates/cw-parse/Cargo.toml` — declares dependencies
- `crates/cw-server/Cargo.toml` — declares dependencies
- `crates/cw-telemetry/Cargo.toml` — declares dependencies
- `crates/cw-update/Cargo.toml` — declares dependencies
- `crates/cw-vault/Cargo.toml` — declares dependencies
- `crates/cw-wiki/Cargo.toml` — declares dependencies
- `crates/openui-lang/Cargo.toml` — declares dependencies

## How it works

```mermaid
flowchart LR
    n0[codewiki-app]
    n1[codewiki-mcp]
    n2[codewiki]
    n3[cw-client]
    n4[cw-core]
    n5[cw-embed]
    n6[cw-graph]
    n7[cw-illustrate]
    n8[cw-index]
    n9[cw-mermaid]
    n10[cw-parse]
    n11[cw-server]
    n12[cw-telemetry]
    n13[cw-update]
    n14[cw-vault]
    n15[cw-wiki]
    n16[openui-lang]
    n17[CodeWiki]
    n0 --> n3
    n0 --> n4
    n0 --> n7
    n0 --> n9
    n0 --> n12
    n0 --> n13
    n0 --> n16
    n1 --> n3
    n1 --> n4
    n1 --> n12
    n2 --> n3
    n2 --> n4
    n2 --> n8
    n2 --> n11
    n2 --> n12
    n2 --> n14
    n2 --> n15
    n3 --> n4
    n5 --> n4
    n6 --> n4
    n7 --> n16
    n8 --> n4
    n8 --> n10
    n10 --> n4
    n11 --> n4
    n11 --> n5
    n11 --> n7
    n11 --> n8
    n11 --> n12
    n11 --> n14
    n11 --> n15
    n12 --> n4
    n14 --> n4
    n15 --> n4
    n15 --> n5
    n15 --> n6
    n15 --> n7
    n15 --> n8
    n15 --> n10
    n15 --> n14
```

The workspace has three layers.

The top layer holds the programs. [[codewiki]] is the command line and the backend server. [[codewiki-app]] is the Windows desktop app. [[codewiki-mcp]] is a stdio bridge between coding agents and the backend. Nothing depends on them.

The middle layer holds the engine. [[cw-server]] is the HTTP API of the backend. [[cw-wiki]] is the generation pipeline. It uses [[cw-parse]] to read source, [[cw-index]] to keep the SQLite index, [[cw-vault]] for the note files, [[cw-graph]] for graphs, [[cw-embed]] for semantic search and [[cw-illustrate]] for note pictures.

The bottom layer is [[cw-core]]: shared identifiers, hashing, configuration and errors. Twelve crates use it. [[cw-mermaid]], [[cw-update]] and [[openui-lang]] have no workspace dependencies.

The app's UI comes from crates.io, so the diagram shows no arrow to it. `crates/codewiki-app/Cargo.toml` pins `gpui-kit` to exactly 1.0.0, which runs on Zed's published GPUI 0.3.0. It takes `gpui-mui` 0.3.1, the Material UI port, which `crates/codewiki-app/src/mui.rs` re-exports as `crate::mui`. Version 0.3.1 gives the Menu and Autocomplete lists a vertical scrollbar. `gpui-mui` pulls in `gpui-kinetic` 0.2.1 for springs and entrances. The app's glass, brand colors, name and logo reach `gpui-mui` at run time through a `Host` value.

The app and the MCP bridge do not link the engine. Both reach the backend through [[cw-client]]. [[cw-telemetry]] gives the programs and the server opt-in error reports. The app also uses [[cw-update]] for self-update, [[cw-mermaid]] for diagrams and [[openui-lang]] for model-written UI, which [[cw-illustrate]] uses too.

The diagram leaves out dev-dependencies.

## Depends on

- [[codewiki-app]] — used by 0 other packages
- [[codewiki-mcp]] — used by 0 other packages
- [[codewiki]] — used by 0 other packages
- [[cw-client]] — used by 3 other packages
- [[cw-core]] — used by 12 other packages
- [[cw-embed]] — used by 2 other packages
- [[cw-graph]] — used by 1 other package
- [[cw-illustrate]] — used by 3 other packages
- [[cw-index]] — used by 3 other packages
- [[cw-mermaid]] — used by 1 other package
- [[cw-parse]] — used by 2 other packages
- [[cw-server]] — used by 1 other package
- [[cw-telemetry]] — used by 4 other packages
- [[cw-update]] — used by 1 other package
- [[cw-vault]] — used by 3 other packages
- [[cw-wiki]] — used by 2 other packages
- [[openui-lang]] — used by 2 other packages
- [[CodeWiki (codewiki-python)]] — used by 0 other packages

## Gotchas

- Keep the arrows pointing down. The app must not depend on the engine crates. It goes through [[cw-client]] over HTTP, and takes [[cw-core]] only for paths and log files.
- [[cw-core]] is the base of most crates. A change to it rebuilds nearly the whole workspace.
- [[cw-wiki]] depends on seven workspace crates: [[cw-core]], [[cw-embed]], [[cw-graph]], [[cw-illustrate]], [[cw-index]], [[cw-parse]] and [[cw-vault]]. Its dev-dependencies are not in the diagram.
- [[cw-vault]] depends on [[cw-core]] alone, plus `serde`, `serde_json` and `similar`, and a Windows-only dev-dependency, `windows-sys`, for a test. Do not add an engine crate to it.
- [[cw-parse]] depends on [[cw-core]] among the workspace crates, and logs through the `log` crate. It reads workflow files with `serde-saphyr` 3, default features off and only `deserialize` on.
- [[openui-lang]] has no dependencies on purpose. Do not add a UI dependency to it.
- A change to the controls or the motion is made in the `gpui-mui` or `gpui-kinetic` repository and released there. The app takes it by raising the `gpui-mui` version. A weekly check keeps one issue open while crates.io holds a newer `gpui-kit`, `gpui-mui` or `gpui-kinetic` than the lock file. See [[From Push to Release]].
- The workspace needs Rust 1.100, because GPUI 0.3.0 calls `str::trim_prefix`.
- The root `Cargo.toml` patches `gpui-base` to `vendor/gpui-base`: version 1.0.0 plus a few additions. Drop or re-patch it when `gpui-kit` is bumped.
- A dependency with both a path and a version must keep that version equal to the target crate's own (0.10.1 now, the workspace version). Raise them together.
- [[cw-mermaid]] has one dependency, `merman`, with default features off on purpose: they pull in the EPL-2.0 ELK layout. Without `system-fonts` every PNG render fails.
- `windows` and `windows-sys` are 0.101 in the app, [[cw-core]] and [[cw-vault]]; `windows-registry` 0.6 is shared by the app and [[cw-update]]. Keep them in line.

## See also

- [[_index]]
