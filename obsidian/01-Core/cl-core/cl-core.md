---
tags: [core, cl-core]
---

# cl-core

> Shared identifiers, hashing, configuration and error types for CodeLore.

## What it does

`cl-core` is the base crate of CodeLore. It holds what every other crate needs and nothing that depends on them: the data model (files, symbols, edges), content hashing, one error type, per-user paths, logs, the settings file with its secrets, and the small files that say what coding agents may do. Those are the switch for auto explaining, the list of folders closed to agents, the two switches for opening and closing projects (`agent_projects`), and the memory of the hooks (`hook_head`, `hook_briefed`). The parser, index, graph, backend, app and MCP bridge all depend on it, so it must stay small and free of heavy dependencies.

## Source

- `crates/cl-core/Cargo.toml` — package manifest
- `crates/cl-core/src/lib.rs` — crate root

## How it works

The crate root only declares the modules and re-exports `Error`, `Result`, the hash helpers (`normalize_text`, `sha256_hex`, `source_hash`) and everything in [[Model Module]], so callers write `cl_core::Symbol`.

It also defines shared constants. `VAULT_DIR` (`obsidian`) and `MANIFEST_DIR` (`.codelore`, inside the vault) fix where the generated notes and their machine data live. `CLAIM_MINUTES` (30) is how long a listed note stays reserved for one coding agent. `CLIENT_HEADER` and `MCP_CLIENT` let the backend see that the MCP bridge called; `LEGACY_CLIENT_HEADER` is the header name of a bridge from the CodeWiki days, still read until a later release. `COVERAGE_REPORTS` lists, in order, the 12 places where the backend looks for an LCOV or Cobertura report when no path is given. `VERSION` comes from the package manifest, so all binaries report one version.

`DEV_BUILD` follows debug assertions, and `APP_NAME` follows `DEV_BUILD`. A debug build calls itself "CodeLore Dev"; a release build is "CodeLore".

## Items

Modules:

- [[Agent Facts Module]] — the owner's switch for what a coding agent's tool-use hook says about its own project.
- [[Agent Projects Module]] — what coding agents may do with CodeLore's project list.
- [[Agents Off Module]] — the list of folders closed to coding agents.
- [[Auto Explain Module]] — the switch for auto explaining.
- [[Backend Lock Module]] — one backend for each data directory.
- [[Env Module]] — environment variables of CodeLore, read by their suffix.
- [[Error Module]] — one error type shared by the engine crates.
- [[Hash Module]] — content hashing used for change detection.
- [[Hook Briefed Module]] — the projects an agent hook has already judged for a session.
- [[Hook Head Module]] — the commit an agent hook last judged, for each repository.
- [[Hook Log Module]] — A local log of what the tool-use hook told agents about their own project.
- [[Logs Module]] — log files of the programs, under `<data dir>/logs`.
- [[Model Module]] — data model shared between the parser, index, graph and API layers.
- [[Paths Module]] — locations of per-user data.
- [[Proposal Review Module]] — how the wiki's proposal queue is reviewed.
- [[Secret Module]] — secrets kept in a settings file: API keys and the token of a remote backend.
- [[Settings Module (cl-core)]] — settings the backend keeps for its user: which embedder serves semantic search, and the keys and addresses it needs.
- [[Vault Meta Module]] — where a vault keeps its machine metadata: `crate::MANIFEST_DIR`, or the folder a vault made by CodeWiki has, `LEGACY_MANIFEST_DIR`.

Defined at the crate root:

- `pub const VERSION: &str` — crate version, exposed so binaries report one consistent version string.
- `pub const DEV_BUILD: bool` — whether this is a development build (debug assertions on). A development build keeps its own folders (`paths::APP_FOLDER`) and its own name, so that one run from the sources never shares a backend, an index or settings with an installed CodeLore on the same machine.
- `pub const APP_NAME: &str` — the name the app shows in its title, its tray icon and its notifications.
- `pub const VAULT_DIR: &str` — folder, relative to a repository root, that holds the generated vault.
- `pub const MANIFEST_DIR: &str` — folder inside the vault that holds machine metadata. Never rendered as notes.
- `pub const CLAIM_MINUTES: u64` — how many minutes a note listed for a coding agent stays reserved for it. Other agents are not offered the note until this time has passed.
- `pub const CLIENT_HEADER: &str` — request header in which a client of the backend says what it is. Only the MCP bridge sends it; the backend reports when a bridge last called.
- `pub const LEGACY_CLIENT_HEADER: &str` — the name `CLIENT_HEADER` had when CodeLore was called CodeWiki. The backend still reads it, from a bridge of an older version; a later release removes it.
- `pub const MCP_CLIENT: &str` — what the MCP bridge sends in `CLIENT_HEADER`.
- `pub const COVERAGE_REPORTS: [&str; 12]` — where a coverage report is looked for when no path is given, relative to the repository root. The backend reads the first that exists; the app lists them when there is none.

## Used by

- [[codelore-app]] — from `APP_IDENTITY`, `after_hide`, `init_app`, `note_file`
- [[Explanations Module]] — from `approve_keeping_by`, `approve_waiting`, `brief`, `fits_all`
- [[Query Module]] — from `answer`, `list_notes`, `notes_citing`, `overview`
- [[Briefing Module]] — from `a_vault_made_by_codewiki_is_found_too`, `brief_for`, `other_project_briefing`, `project`
- [[Paths Module]] — from `APP_FOLDER`, `LEGACY_APP_FOLDER`, `LEGACY_UNIX_FOLDER`, `UNIX_FOLDER`
- [[Submit Module]] — from `check_base`, `file_proposal`, `pictures`, `submit`
- [[Service Module]] — from `built`, `index_note`, `index_notes`, `is_stale`
- [[cl-server]] — from `backend_status_needs_the_token_and_counts_only_bridge_calls`, `call_as`, `call_as_legacy_bridge`

## Tested by

153 tests inline in the crate's source files.

```sh
cargo test -p cl-core
```

## What the tests protect

The tests live inside the crate's own files; there is no `tests` folder. Eleven modules carry a test block: the agent switches (`agent_projects`, `agents_off`, `auto_explain`), hashing, the two hook memories, logs, the data model, paths, secrets and settings. Each module note says what its tests hold. In short they pin down content hashing and line-ending handling, the signature check of a webhook, where data and logs live, the log level and the secret filter, the order of settings lookup, and how a secret is stored.

The crate root `crates/cl-core/src/lib.rs` has no test. Its constants (`VAULT_DIR`, `MANIFEST_DIR`, `CLAIM_MINUTES`, `CLIENT_HEADER`, `LEGACY_CLIENT_HEADER`, `MCP_CLIENT`) and the choice of `DEV_BUILD` and `APP_NAME` are protected only where another crate's test happens to use them. The `Error` type has no unit test either; other crates' suites reach it only on a few error paths.

This crate sits under every other one, so a break here often shows first in a suite of another crate, such as `cl-wiki` or `cl-server`.

## Gotchas

- `DEV_BUILD` is set at compile time by debug assertions. A debug build uses its own folders and name, so it never shares a backend, index or settings with an installed CodeLore. A release build run from the sources does share them.
- `MANIFEST_DIR` is inside the vault but is never rendered as notes; do not put readable content there. A vault made by CodeWiki keeps its older folder name; `vault_meta` knows both.
- Changing `CLAIM_MINUTES` changes how long other agents wait for a claimed note.
- The switches in `agent_projects` and the other agent files are plain files in the data folder, read by other programs (the MCP bridge, the hooks) at each use. Opening is on by default, closing is off.
- The shared logger keeps every record at Info and above, but below that only records from CodeLore's own crates and GPUI. Debug and Trace lines of other crates, such as the HTTP client, are never written, because they hold request addresses with their query, bytes sent and the backend token. Raising the log level does not bring them back.
- The logger also drops one gpui warning on purpose: the failed load of the font probe family, which the UI toolkit asks for to learn the fallback font. A real missing font is still logged.
- Log settings read `CODELORE_*` variables first and the old `CODEWIKI_*` names after them, so a bridge from a 0.10 install still works.
- The crate must stay light. Its manifest holds only `hex`, `log`, `serde`, `serde_json`, `sha2` and `thiserror`, plus `windows-sys` on Windows for encrypting secrets. A heavy dependency added here is paid for by every other crate.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
