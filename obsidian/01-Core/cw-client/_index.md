---
tags: [moc, core, cw-client]
---

# Core / cw-client — Map of Content

> Notes for `cw-client`: 8 concepts.

## Notes

- [[Backend]] — `Backend` struct defined in `cw_client` with 31 methods.
- [[cw-client]] — client for the CodeLore backend: discovery, autostart and HTTP calls.
- [[Local Module]] — the backend on this machine: whether it runs, starting one, and stopping one that hung or was replaced.
- [[Remote Module]] — A backend on another machine, or in Docker, that the user chose in the app instead of naming it with `CODELORE_URL`.
- [[Started]] — A backend this process started.
- [[Starts]] — the backends this process starts.
- [[Tests of cw-client]] — tests of the `cw-client` crate in `crates/cw-client/tests`: 1 file, 1 test.
- [[Win32 Module (cw-client)]] — the Win32 calls of the client, its only `unsafe` code: ending the process of a backend that hung and that no running program started (`crate::local`).

## See also

- [[_HOME]]
- [[01-Core/_index|Core]]
