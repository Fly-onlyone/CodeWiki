---
tags: [architecture, flow]
---

# Crate Dependency Flow

> How the 18 workspace crates depend on each other, from entry points down to shared foundations.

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
- `crates/gpui-mui/Cargo.toml` — declares dependencies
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
    n16[gpui-mui]
    n17[openui-lang]
    n0 --> n3
    n0 --> n4
    n0 --> n7
    n0 --> n9
    n0 --> n12
    n0 --> n13
    n0 --> n16
    n0 --> n17
    n1 --> n3
    n1 --> n4
    n1 --> n12
    n2 --> n4
    n2 --> n8
    n2 --> n11
    n2 --> n12
    n2 --> n14
    n2 --> n15
    n3 --> n4
    n5 --> n4
    n6 --> n4
    n7 --> n17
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

[[gpui-mui]] is the app's Material UI port: controls, motion springs, icons and the zoom scale. It has its own version (0.1.0) and depends on no workspace crate, only on `gpui-kit` from outside, any 0.9.x. The app pins `gpui-kit` exactly and re-exports the port as `crate::mui`. The app's glass, brand colors, name and logo reach the crate at run time through a `Host` value, so the arrow points one way only.

The app and the MCP bridge do not link the engine. Both reach the backend through [[cw-client]], which finds it, starts it if needed and makes the HTTP calls. [[cw-telemetry]] gives the programs and the server opt-in error reports. The app also uses [[cw-update]] for self-update, [[cw-mermaid]] for diagrams and [[openui-lang]] for model-written UI, which [[cw-illustrate]] uses too.

The app has Windows-only outside dependencies: the tray icon, the autostart registry value, raw Win32 calls kept in one file, and the `windows` crate for toast notifications.

Some dependencies carry a version next to their path: the workspace version (0.8.1) for most, 0.1.0 for gpui-mui. The diagram leaves out dev-dependencies.

## Depends on

- [[codewiki-app]] — used by 0 workspace crates
- [[codewiki-mcp]] — used by 0 workspace crates
- [[codewiki]] — used by 0 workspace crates
- [[cw-client]] — used by 2 workspace crates
- [[cw-core]] — used by 12 workspace crates
- [[cw-embed]] — used by 2 workspace crates
- [[cw-graph]] — used by 1 workspace crates
- [[cw-illustrate]] — used by 3 workspace crates
- [[cw-index]] — used by 3 workspace crates
- [[cw-mermaid]] — used by 1 workspace crates
- [[cw-parse]] — used by 2 workspace crates
- [[cw-server]] — used by 1 workspace crates
- [[cw-telemetry]] — used by 4 workspace crates
- [[cw-update]] — used by 1 workspace crates
- [[cw-vault]] — used by 3 workspace crates
- [[cw-wiki]] — used by 2 workspace crates
- [[gpui-mui]] — used by 1 workspace crates
- [[openui-lang]] — used by 2 workspace crates

## Gotchas

- Keep the arrows pointing down. The app must not depend on the engine crates. It goes through [[cw-client]] over HTTP. The app takes [[cw-core]] only for paths and log files.
- [[cw-core]] is the base of most crates. A change to it rebuilds nearly the whole workspace.
- [[openui-lang]] has no dependencies on purpose, and [[cw-illustrate]] builds on it. Do not add a UI dependency to it.
- [[gpui-mui]] must stay free of workspace crates and of app code. Anything app-specific goes in through the `Host`, so the crate can be published on its own.
- A dependency with both a path and a version must keep that version equal to the target crate's own version: 0.8.1 for most, 0.1.0 for gpui-mui. Raise them together, or a publish build fails to resolve.
- [[cw-mermaid]] turns merman's default features off on purpose: they pull in the EPL-2.0 ELK layout. A PNG render needs the `system-fonts` feature, or every raster render fails.
- The app's `windows`, `windows-sys` and `windows-registry` crates are already in the tree through GPUI. Keep their versions and features in line with GPUI, or the build pulls in a second copy.

## See also

- [[_index]]
