---
tags: [moc, core, codelore-mcp]
---

# Core / codelore-mcp — Map of Content

> Notes for `codelore-mcp`: 18 concepts.

## Notes

- [[Bridge]] — `Bridge` struct defined in `codelore_mcp::bridge` with 3 methods.
- [[Bridge Module]] — the bridge: its backend connection, the check that runs before every tool call, and the answers it gives to a refused one.
- [[Build Module (codelore-mcp)]] — embeds the icon and the version information in the Windows program.
- [[ChangeParams]] — `ChangeParams` struct defined in `codelore_mcp::params`.
- [[ClaimIds]] — the agent ids this bridge lists notes under.
- [[Claims Module (codelore-mcp)]] — the ids this bridge lists notes under, and the notes each id holds.
- [[codelore-mcp]] — MCP stdio bridge between coding agents and the CodeLore backend.
- [[Format Module]] — what the tools answer, in words: the text made of a backend's JSON answer.
- [[Guard Module]] — which tool calls coding agents may make: folders closed to them in CodeLore's settings get no tools, and cross-project tools do not show listed projects.
- [[Params Module]] — the arguments of the tools.
- [[RepoArg]] — A tool's `repo` argument: a folder path or a repository id or name.
- [[RepoParam]] — `RepoParam` struct defined in `codelore_mcp::params`.
- [[Server Module]] — what the server tells an agent that connects, and how it answers a call to a tool.
- [[Tests of codelore-mcp]] — tests of the `codelore-mcp` crate in `crates/codelore-mcp/tests`: 2 files, 2 tests.
- [[Tools Module]] — the tools of the bridge, in groups.
- [[Verdict]] — whether a tool call may go ahead.
- [[WrittenPicture]] — `WrittenPicture` struct defined in `codelore_mcp::params`.
- [[WrittenSection]] — `WrittenSection` struct defined in `codelore_mcp::params`.

## Folders

- [[01-Core/codelore-mcp/tools/_index|tools]] — 3 notes

## See also

- [[_HOME]]
- [[01-Core/_index|Core]]
