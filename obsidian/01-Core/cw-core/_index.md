---
tags: [moc, core, cw-core]
---

# Core / cw-core — Map of Content

> Notes for `cw-core`: 30 concepts.

## Notes

- [[Agent Facts Module]] — the owner's switch for what a coding agent's tool-use hook says about its own project.
- [[Agent Projects Module]] — what coding agents may do with CodeLore's project list.
- [[Agents Off Module]] — the list of folders closed to coding agents.
- [[Auto Explain Module]] — the switch for auto explaining.
- [[Backend Lock Module]] — one backend for each data directory.
- [[Confidence]] — how sure the resolver is that an edge is real.
- [[Count]] — how many waiting notes a session explains.
- [[cw-core]] — shared identifiers, hashing, configuration and error types for CodeLore.
- [[Env Module]] — environment variables of CodeLore, read by their suffix.
- [[Error]] — the error every engine crate returns.
- [[Error Module]] — one error type shared by the engine crates.
- [[Hash Module]] — content hashing used for change detection.
- [[Hook Briefed Module]] — the projects an agent hook has already judged for a session.
- [[Hook Head Module]] — the commit an agent hook last judged, for each repository.
- [[Hook Log Module]] — A local log of what the tool-use hook told agents about their own project.
- [[Kept]] — what one agent of a session was given, read once.
- [[Key]] — one setting: the environment variable that names it everywhere, and where it sits in the file.
- [[Language]] — source language of a file.
- [[Logs Module]] — log files of the programs, under `<data dir>/logs`.
- [[Model Module]] — data model shared between the parser, index, graph and API layers.
- [[Paths Module]] — locations of per-user data.
- [[Proposal Review Module]] — how the wiki's proposal queue is reviewed.
- [[Resolved]] — the settings in effect: for each one, the environment variable when it is set, otherwise the saved value, otherwise the default.
- [[Secret Module]] — secrets kept in a settings file: API keys and the token of a remote backend.
- [[Settings]] — what `settings.json` holds.
- [[Settings Module (cw-core)]] — settings the backend keeps for its user: which embedder serves semantic search, and the keys and addresses it needs.
- [[Symbol]] — A named code entity.
- [[SymbolKind]] — what kind of item a symbol is.
- [[Vault Meta Module]] — where a vault keeps its machine metadata: `crate::MANIFEST_DIR`, or the folder a vault made by CodeWiki has, `LEGACY_MANIFEST_DIR`.
- [[Visibility]] — who can reach a symbol.

## Folders

- [[01-Core/cw-core/secret/_index|secret]] — 1 notes

## See also

- [[_HOME]]
- [[01-Core/_index|Core]]
