---
tags: [core, codelore, module]
---

# Commands Module (commands)

> `reindex`, `status`, `search` and `symbol`: the index as it is.

## What it does

This module holds the `codelore` command handlers that work on the code index itself: `reindex` rebuilds it, `status` summarises the repository and wiki, `search` queries it and `symbol` looks up a name. They are the plain commands behind the same data that the MCP tools serve.

## Source

- `crates/codelore/src/commands/index.rs` — module `codelore::commands::index`

## How it works

Each handler opens the index with `service::open_index`.

- `reindex` runs `service::reindex` and prints how many files, symbols and edges were indexed, plus how many files had syntax errors when any did.
- `status` loads the vault metadata and counts proposals whose status is pending. It prints the repository path (without the Windows `\\?\` prefix), the numbers of indexed files, symbols and notes, pending proposals, the last indexed commit (or `none`), and whether the wiki is stale.
- `search` calls `cw_wiki::semantic::search_with` with no embedder, so it matches by words alone and sends nothing to a model server. It passes the optional kind filter and the limit. It prints one line for each hit, or JSON when `--json` is given. Newlines in snippets become spaces.
- `symbol` prints up to 20 symbols whose name matches, with kind, file, line and signature.

## Items

- `pub(super) fn reindex(root: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn status(root: &Path, vault: &Path) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `search` — internal function, returns `Result<()>`; called by `run`.
- `pub(super) fn symbol(root: &Path, name: String) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.

## Depends on

- [[Service Module]] — uses `is_stale`, `open_index`, `reindex`
- [[Index]] — uses `files`, `find_symbols`, `symbols`
- [[cw-client]] — uses `replace`
- [[Error Module]] — uses `Result`
- [[Paths Module]] — uses `strip_verbatim`
- [[Proposal Module]] — uses `list`
- [[Semantic Module]] — uses `search_with`
- [[VaultMeta]] — uses `load`

## Used by

- [[Commands Module (codelore)]] — from `run`

## Tested by

No test reaches this code.

## Gotchas

- `status` needs the vault folder as well as the repository; it fails if the vault metadata cannot be loaded.
- `symbol` always caps at 20 matches and has no JSON mode.
- `search` prints nothing, not even a message, when there are no hits.
- `search` never uses the embedder, so a word in another form finds less here than in the app or the MCP tools, which embed the query too.
- `reindex` and `status` ignore `--json`; only `search` honours it.

## See also

- [[_index]]
- [[codelore]]
