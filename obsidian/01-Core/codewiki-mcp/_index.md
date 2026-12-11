---
tags: [moc, core, codewiki-mcp]
---

# Core / codewiki-mcp — Map of Content

> Notes for `codewiki-mcp`: 14 concepts.

## Notes

- [[Bridge]] — `Bridge` struct defined in `codewiki_mcp::bridge` with 3 methods.
- [[Bridge Module]] — the bridge: its backend connection, the check that runs before every tool call, and the answers it gives to a refused one.
- [[ChangeParams]] — `ChangeParams` struct defined in `codewiki_mcp::params`.
- [[ClaimIds]] — the agent ids this bridge lists notes under.
- [[Claims Module (codewiki-mcp)]] — the ids this bridge lists notes under, and the notes each id holds.
- [[codewiki-mcp]] — MCP stdio bridge between coding agents and the CodeWiki backend.
- [[Format Module]] — what the tools answer, in words: the text made of a backend's JSON answer.
- [[Guard Module]] — which tool calls coding agents may make: folders closed to them in CodeWiki's settings get no tools, and cross-project tools do not show listed projects.
- [[Params Module]] — the arguments of the tools.
- [[RepoArg]] — A tool's `repo` argument: a folder path or a repository id or name.
- [[RepoParam]] — `RepoParam` struct defined in `codewiki_mcp::params`.
- [[Tools Module]] — the tools of the bridge, in groups.
- [[WrittenPicture]] — `WrittenPicture` struct defined in `codewiki_mcp::params`.
- [[WrittenSection]] — `WrittenSection` struct defined in `codewiki_mcp::params`.

## Folders

- [[01-Core/codewiki-mcp/tools/_index|tools]] — 3 notes

## See also

- [[_HOME]]
- [[01-Core/_index|Core]]
