---
tags: [core, codelore-mcp, module]
---

# Server Module

> What the server tells an agent that connects, and how it answers a call to a tool.

## What it does

This module is what an agent meets first when it connects to the CodeLore bridge. It holds the text the server hands the agent about its tools, and the handler that answers each tool call. It also joins the tool groups into one router.

## Source

- `crates/codelore-mcp/src/server.rs` — module `codelore_mcp::server`

## How it works

When an agent connects, `get_info` answers with the server's name, its version and the capability to list tools. It adds the instructions text. `instructions` takes the fixed text and swaps the skill name `using-codelore` for the one of the plugin that started the server. In a session started by the plugin from before the rename, `cl_core::env::legacy_launch` is true and the name becomes `using-codewiki`, the only skill that host has.

When the agent calls a tool, `call_tool` first copies the bridge and runs `screen` on the arguments in a blocking task. If `screen` returns text, that text is the answer and the call stops there. Otherwise the call goes to the router built by `tool_router`, which adds the project, code, quality, notes and review tool groups, and its result goes through `answered`.

## Items

- `const INSTRUCTIONS: &str` — what the server tells an agent about its tools. The plugin-qualified name in it, the skill `using-codelore`, is CodeLore's: `instructions` gives the old plugin's for a launch under CodeWiki's names.
- `pub(crate) fn instructions(legacy: bool) -> String` — the server's instructions for the plugin of this launch: the skill is `using-codelore`, or `using-codewiki` in a session the plugin of before the rename started (`legacy`, `cl_core::env::legacy_launch`), whose host has only that skill.

## Depends on

- [[Env Module]] — uses `plugin_name`

## Used by

- [[codelore-mcp]] — from `get_info`

## Tested by

- `crates/codelore-mcp/src/tests/kept.rs`
- `crates/codelore-mcp/src/tests/texts.rs`

```sh
cargo test -p codelore-mcp tests::kept::
cargo test -p codelore-mcp tests::texts::
```

## What the tests protect

The tests promise that the instructions name the skill of the plugin that started the server, the new name or the old one, and that nothing else in the text differs. The router is checked to hold the two review tools and the expected total of tools, so a tool group dropped from it would fail.

The screen and the handling of refusals are tested on their own, outside this module. `crates/codelore-mcp/tests/kept_folder.rs` calls the real program in a kept folder, so a call that skips the screen, or a screen that gets the wrong tool name, is noticed. A test also holds the instructions to the one sentence about `open_project` there. The server's name, version and capabilities are unchecked, and so is whether the instructions mention every tool.

## Gotchas

- The screen runs before the router, so a folder closed to agents starts no backend and gets only the refusal text.
- `#[tool_handler]` writes its own `call_tool` only when none exists. The explicit one here is the macro's body placed behind the screen. Removing it drops the screen without any error.
- The instructions are a plain string. A new tool needs a mention there, or an agent will not learn of it.
- The skill-name swap is a text replace. Any other use of `using-codelore` in that string would be changed too.

## See also

- [[_index]]
- [[codelore-mcp]]
