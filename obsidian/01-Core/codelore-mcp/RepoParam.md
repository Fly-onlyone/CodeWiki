---
tags: [core, codelore-mcp]
---

# RepoParam

> `RepoParam` is the argument of the tools that need only a repository, such as `get_architecture`, `get_health` and `get_dead_code`.

## What it does

`RepoParam` is the argument of the tools that need only a repository, such as `get_architecture`, `get_health` and `get_dead_code`. It has one optional field, `repo`.

## Source

- `crates/codelore-mcp/src/params.rs` — definition of `RepoParam`

## How it works

The agent's JSON is read into the struct. When `repo` is absent, it stays empty and the tool uses the directory the agent runs in. Its doc comment is part of the schema the agent reads. [[Bridge]] then resolves the value to a repository id. Other argument types are in [[Params Module]].

## Items

Declared as `pub(crate) struct RepoParam`.

## Used by

- [[codelore-mcp]] — from `get_architecture`, `get_dead_code`, `get_health`, `get_hotspots`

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

The tests pass `RepoParam` to tools such as the overview and opening a project. They promise that no value means the folder the agent runs in, and that a path, an id or a name of a listed project finds it. A kept repository is refused. When the owner turned opening off, an unlisted folder is not added.

The struct is always built in code. No test reads it from the agent's JSON or checks its schema.

## Gotchas

- The value may be a path, an id or a name; the bridge decides which, and may refuse it when the owner keeps that folder from agents.

## See also

- [[_index]]
- [[Params Module]]
