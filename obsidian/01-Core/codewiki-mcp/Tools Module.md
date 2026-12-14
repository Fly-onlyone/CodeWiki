---
tags: [core, codewiki-mcp, module]
---

# Tools Module

> The tools of the bridge, in groups.

## What it does

This module groups the MCP tools the bridge offers. Each group is one `#[tool_router]` block of `Bridge`, and the server adds the groups together into the one list of tools an agent sees. The module itself only declares the submodules: code questions, notes, projects, quality and review.

## Source

- `crates/codewiki-mcp/src/tools.rs` — module `codewiki_mcp::tools`

## How it works

Each submodule defines one router with `#[tool_router]`, whose methods are the tools. The server merges the routers, so adding a tool means putting it in the fitting group. See [[Notes Module]] for the wiki tools, [[Projects Module]] for the project list and [[Review Module (tools)]] for proposals.

## Items

Submodules: [[Notes Module]], [[Projects Module]], [[Review Module (tools)]].

## Tested by

No test reaches this code.

## Gotchas

- Only `review` is `pub(crate)`; the others are private to this module and reached through their router.
- A new submodule is not offered to agents until the server adds its router.

## See also

- [[_index]]
- [[codewiki-mcp]]
