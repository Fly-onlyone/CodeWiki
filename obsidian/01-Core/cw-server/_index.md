---
tags: [moc, core, cw-server]
---

# Core / cw-server — Map of Content

> Notes for `cw-server`: 21 concepts.

## Notes

- [[Activity]] — `Activity` struct defined in `cw_server::activity` with 4 methods.
- [[Activity Module]] — what the backend is doing right now, for `GET /v1/status`.
- [[Api Module]] — routes and handlers.
- [[AppState]] — `AppState` struct defined in `cw_server`.
- [[Claims]] — `Claims` struct defined in `cw_server::claims` with 5 methods.
- [[Claims Module]] — which waiting notes an agent holds.
- [[cw-server]] — HTTP API of the CodeWiki backend.
- [[Embed Job Module]] — the background embedding job: the one long job that may run.
- [[Host]] — what the backend asks of the program it runs in: the embedder it embeds with.
- [[Inner]] — `Inner` struct defined in `cw_server`.
- [[Job (cw-server)]] — A job as a page shows it.
- [[Jobs (cw-server)]] — the job that runs, or the last one that ran.
- [[Pending Module]] — how many proposals wait in each repository, for `GET /v1/status`.
- [[Phase]] — `Phase` enum defined in `cw_server::embed_job` with 1 methods.
- [[ProposalCounts]] — the count that runs, if one does.
- [[Repos Module]] — the list of repositories this backend manages, stored as `repos.json`.
- [[ServerConfig]] — `ServerConfig` struct defined in `cw_server`.
- [[Settings Module (cw-server)]] — what the settings routes do: describe the settings in effect, and change the saved ones.
- [[Tests of cw-server]] — tests of the `cw-server` crate in `crates/cw-server/tests`: 1 file, 6 tests.
- [[Tests of cw-server (api.rs)]] — tests of the `cw-server` crate in `crates/cw-server/tests/api.rs` and the files it holds as modules: 8 files, 53 tests.
- [[Workspace Module (cw-server)]] — views across every repository the backend manages.

## Folders

- [[01-Core/cw-server/api/_index|api]] — 7 notes

## See also

- [[_HOME]]
- [[01-Core/_index|Core]]
