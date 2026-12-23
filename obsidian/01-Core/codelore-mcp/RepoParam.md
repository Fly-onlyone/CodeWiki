---
tags: [core, codelore-mcp]
---

# RepoParam

> `RepoParam` struct defined in `codelore_mcp::params`.

## What it does

`RepoParam` is the argument of the tools that need only a repository, such as `get_architecture`, `get_health` and `get_dead_code`. It has one optional field, `repo`.

## Source

- `crates/codelore-mcp/src/params.rs` — definition of `RepoParam`

## How it works

The agent's JSON is read into the struct. When `repo` is absent, it stays empty and the tool uses the directory the agent runs in. Its doc comment is part of the schema the agent reads. [[Bridge]] then resolves the value to a repository id. Other argument types are in [[Params Module]].

## Items

Declared as `pub(crate) struct RepoParam`.

## Used by

- [[codelore-mcp]] — from `call_checks_a_repository_registered_by_the_call`, `get_architecture`, `get_dead_code`, `get_health`

## Tested by

- `crates/codelore-mcp/src/tests/projects.rs`
- `crates/codelore-mcp/src/tests/review.rs`
- `crates/codelore-mcp/src/tests/screen.rs`

```sh
cargo test -p codelore-mcp tests::projects::
cargo test -p codelore-mcp tests::review::
cargo test -p codelore-mcp tests::screen::
```

## Gotchas

- The value may be a path, an id or a name; the bridge decides which, and may refuse it when the owner keeps that folder from agents.

## See also

- [[_index]]
- [[Params Module]]
