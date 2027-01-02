---
tags: [core, codelore-mcp]
---

# ChangeParams

> `ChangeParams` is the argument of the two tools that judge a change: `get_change_risk` and `get_impacted_tests`.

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

- `crates/codelore-mcp/src/tests/projects.rs`
- `crates/codelore-mcp/src/tests/review.rs`
- `crates/codelore-mcp/src/tests/screen.rs`

```sh
cargo test -p codelore-mcp tests::projects::
cargo test -p codelore-mcp tests::review::
cargo test -p codelore-mcp tests::screen::
```

## What the tests protect

The listed test files build the bridge that serves `get_change_risk` and `get_impacted_tests`, but none of them calls either tool or builds a `ChangeParams`. The only related check counts all the tools the bridge offers, so it notices a tool that is added or removed.

So these could break without those files noticing: the field names an agent sends, the default when `files` or `repo` is left out, and the schema text made from the doc comments.

## Gotchas

- Both fields are optional, so an empty call is valid and means the working tree.
- Paths are relative to the repository root, not to the agent's current folder.

## See also

- [[_index]]
- [[Params Module]]
