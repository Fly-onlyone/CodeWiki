---
tags: [core, codelore-mcp]
---

# ChangeParams

> `ChangeParams` struct defined in `codelore_mcp::params`.

## What it does

`ChangeParams` is the argument of the two tools that judge a change: `get_change_risk` and `get_impacted_tests`. It holds an optional list of repo-relative file paths and an optional repository.

## Source

- `crates/codelore-mcp/src/params.rs` — definition of `ChangeParams`

## How it works

The struct is read from the agent's JSON. Its doc comments become the schema text the agent sees. When `files` is left out, the backend uses the uncommitted changes of the working tree. `repo` falls back to the directory the agent runs in. See [[Params Module]] for the other argument types.

## Items

Declared as `pub(crate) struct ChangeParams`.

## Used by

- [[codelore-mcp]] — from `get_change_risk`, `get_impacted_tests`

## Tested by

No test file reaches this code within three steps.

## Gotchas

- Both fields are optional, so an empty call is valid and means the working tree.
- Paths are relative to the repository root, not to the agent's current folder.

## See also

- [[_index]]
- [[Params Module]]
