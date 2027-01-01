---
tags: [core, codelore-mcp]
---

# RepoArg

> A tool's `repo` argument: a folder path or a repository id or name.

## What it does

Many MCP tools take a `repo` argument. An agent may write a folder path, a repository id, or a repository name there. `RepoArg` keeps which of the two kinds it was, so the guard can treat paths and names differently. It has two cases: `Path` holds an absolute folder, and `IdOrName` holds a bare word.

## Source

- `crates/codelore-mcp/src/guard.rs` — definition of `RepoArg`

## How it works

`repo_arg` in [[Guard Module]] builds it. A value is a `Path` when it is absolute, starts with a drive letter, starts with a dot, or contains a slash or backslash. A path is made absolute against the working directory. Anything else is an `IdOrName`.

`lookup_name` turns it into a name for the repository list. `target` turns it into what the backend receives: a repository id, or an absolute path. `direct_path` makes a folder out of it to test against the closed list.

## Items

Declared as `pub enum RepoArg`.

## Used by

- [[Guard Module]] — from `direct_path`, `lookup_name`, `repo_arg`, `target`

## Tested by

17 tests inline in `crates/codelore-mcp/src/guard.rs`.

- `crates/codelore-mcp/src/tests/backend.rs`
- `crates/codelore-mcp/src/tests/kept.rs`
- `crates/codelore-mcp/src/tests/projects.rs`
- `crates/codelore-mcp/src/tests/review.rs`
- `crates/codelore-mcp/src/tests/screen.rs`
- `crates/codelore-mcp/src/tests/texts.rs`

```sh
cargo test -p codelore-mcp guard::
cargo test -p codelore-mcp tests::backend::
cargo test -p codelore-mcp tests::kept::
cargo test -p codelore-mcp tests::projects::
cargo test -p codelore-mcp tests::review::
cargo test -p codelore-mcp tests::screen::
cargo test -p codelore-mcp tests::texts::
```

## What the tests protect

The tests inside `crates/codelore-mcp/src/guard.rs` hold how a `repo` argument is read:

- `repo_arg` sorts absolute paths, relative paths and bare words into the right case.
- A value with a drive and no root, such as `D:secret`, becomes an absolute `Path` and cannot pass as a name.
- `lookup_name` gives the last component of a missing path, so a missing path can still reach a listed repository.
- `target` never hands the backend a bare word: a name that a registered repository answers to becomes its id, and any other word becomes a folder under the working directory.

Two files send `repo` values through the bridge to a stand-in backend. `crates/codelore-mcp/src/tests/screen.rs` holds that a closed repository is refused whether the value is a path below it, its id, or its name in any case. `crates/codelore-mcp/src/tests/projects.rs` holds that with "Agents may open new projects" off, a listed project answers by path, id and name, an unlisted folder is refused, and nothing is registered. It also holds that `close_project` needs a value and never registers a path in order to remove it.

The index also lists `crates/codelore-mcp/src/tests/backend.rs` and `crates/codelore-mcp/src/tests/texts.rs`, which check nothing about this argument.

Unprotected: no test passes a network share path as a `repo` value.

## Gotchas

- A bare word that no repository answers to is still a folder, under the working directory. It is never passed on as a word.
- A value with a drive but no root, such as `D:secret`, is a `Path`. This stops it passing as a name and slipping past the closed folder list.
- A path is stored already absolute, so compare it with the closed list as it is.
- With "Agents may open new projects" off, a `Path` that is not a listed project is refused instead of registered; an `IdOrName` is only looked up.

## See also

- [[_index]]
- [[Guard Module]]
