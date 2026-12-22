---
tags: [moc, core, cl-server]
---

# Core / cl-server — Map of Content

> Notes for `cl-server`: 23 concepts.

## Notes

- [[Activity]] — `Activity` struct defined in `cl_server::activity` with 6 methods.
- [[Activity Module]] — what the backend is doing right now, for `GET /v1/status`.
- [[Api Module]] — routes and handlers.
- [[AppState]] — `AppState` struct defined in `cl_server`.
- [[cl-server]] — HTTP API of the CodeLore backend.
- [[Claims]] — `Claims` struct defined in `cl_server::claims` with 5 methods.
- [[Claims Module]] — which waiting notes an agent holds.
- [[Embed Job Module]] — the background embedding job: the one long job that may run.
- [[Gate Module]] — how much work for note writers runs at once.
- [[Host]] — what the backend asks of the program it runs in: the embedder it embeds with.
- [[Inner]] — `Inner` struct defined in `cl_server`.
- [[Job (cl-server)]] — A job as a page shows it.
- [[Jobs (cl-server)]] — the job that runs, or the last one that ran.
- [[NoteGate]] — `NoteGate` struct defined in `cl_server::gate` with 6 methods.
- [[Pending Module]] — how many proposals wait in each repository, for `GET /v1/status`.
- [[Phase]] — `Phase` enum defined in `cl_server::embed_job` with 1 methods.
- [[ProposalCounts]] — the count that runs, if one does.
- [[Repos Module]] — the list of repositories this backend manages, stored as `repos.json`.
- [[ServerConfig]] — `ServerConfig` struct defined in `cl_server`.
- [[Settings Module (cl-server)]] — what the settings routes do: describe the settings in effect, and change the saved ones.
- [[Tests of cl-server]] — tests of the `cl-server` crate in `crates/cl-server/tests`: 1 file, 6 tests.
- [[Tests of cl-server (api.rs)]] — tests of the `cl-server` crate in `crates/cl-server/tests/api.rs` and the files it holds as modules: 8 files, 59 tests.
- [[Workspace Module (cl-server)]] — views across every repository the backend manages.

## Folders

- [[01-Core/cl-server/api/_index|api]] — 7 notes

## See also

- [[_HOME]]
- [[01-Core/_index|Core]]
