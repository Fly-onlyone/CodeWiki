---
tags: [core, legacy-names, module]
---

# Codewiki Mcp Module

> `codewiki-mcp`, the MCP bridge under its old name, which plugins installed before the rename start: runs `codelore-mcp` beside it on the same stdio, and writes nothing of its own to stdout, which carries the protocol.

## What it does

This is the `codewiki-mcp` program under its old name. Coding-agent plugins installed before the rename to CodeLore start `codewiki-mcp` from `PATH` to get the MCP bridge. This shim keeps those plugins working: it starts `codelore-mcp`, which sits in the same folder, and passes everything through. See [[legacy-names]] for why the old names exist.

## Source

- `crates/legacy-names/src/bin/codewiki-mcp.rs` — module `legacy_names::bin::codewiki_mcp`

## How it works

`main` calls `legacy_names::forward` with the target `codelore-mcp` and the arguments this program got, then exits with the status that comes back. `forward` looks for `codelore-mcp` beside this executable and runs it on the same stdin, stdout and stderr. The child also gets the `CODELORE_LEGACY` mark, so CodeLore knows an old plugin asked.

The shim writes nothing to stdout, because the MCP protocol travels on it. If `codelore-mcp` is missing or cannot start, one line goes to stderr and the status is 1.

## Items

- `fn main()` — private function.

## Depends on

- [[legacy-names]] — uses `args`, `forward`

## Tested by

No test reaches this code.

## Gotchas

- No Job Object ties `codelore-mcp` to the shim. The child holds the host's stdin pipe itself and ends when that pipe ends. If the shim is killed, the child keeps serving until the host closes the connection or exits.
- Do not print anything from this program to stdout: it would corrupt the protocol stream.

## See also

- [[_index]]
- [[legacy-names]]
