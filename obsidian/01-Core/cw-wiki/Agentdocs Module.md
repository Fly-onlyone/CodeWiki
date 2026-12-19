---
tags: [core, cw-wiki, module]
---

# Agentdocs Module

> Keeps a compact project briefing inside `CLAUDE.md` and `AGENTS.md`.

## What it does

AI agents read `CLAUDE.md` and `AGENTS.md` at the start of every session. This module writes a short briefing into both files. The briefing says where the wiki is, which notes to read for which area, which files change most, and that notes edited by hand are never overwritten. The text sits between two marker comments (`<!-- codelore:start -->` and `<!-- codelore:end -->`). Everything outside the markers belongs to the repository authors and is never touched. A block that an older release wrote between `codewiki` markers is taken over in place.

## Source

- `crates/cw-wiki/src/agentdocs.rs` — module `cw_wiki::agentdocs`

## How it works

`apply` is the entry point. It calls `render` once to build the briefing, then loops over `TARGETS` (`CLAUDE.md` and `AGENTS.md`).

`render` loads the vault metadata and picks the area notes: flow, pattern, operations and decision notes, plus crate notes (a concept note named like its folder). It parses each note and keeps only those with a summary. Rows are sorted so flows come first, then crates, patterns, decisions, the rest. The table shows at most 14 rows; a line says how many more exist. It then asks [[Gitintel Module]] for the top 5 hotspots and lists them with commit and line counts. The last line names the metadata folder as the vault has it (`.codelore`, or `.codewiki` in an old vault), so the warning not to edit it is right for either.

`merge` puts the briefing between `START` and `END`. If both markers exist in order, only the text between them is replaced. If they are missing but the legacy `codewiki` markers are there in order, that block is replaced where it stands, with the new markers. If a file holds both kinds of block, the new block keeps its place and the legacy block is removed, with the blank lines after it. If no block is found, the block is appended. An empty file gets just the block.

A file is written only when the merged text differs from the old text. `apply` returns the names of the files it changed. A missing file counts as empty and is created.

## Items

- `pub const START: &str` — public constant; used by `merge`.
- `pub const END: &str` — public constant; used by `merge`.
- `pub const TARGETS: [&str; 2]` — files the briefing is written to.
- `pub fn render(root: &Path, index: &Index) -> Result<String>` — build the briefing from the vault and the index.
- `const LEGACY_START: &str` — the markers CodeLore wrote when it was called CodeWiki. A block between them is replaced in place by one between `START` and `END`. A later release removes them.
- `fn block_span(text: &str, start: &str, end: &str) -> Option<(usize, usize)>` — where the block between `start` and `end` lies in `text`, from the start marker to the end of the end marker, when both are there in that order.
- `pub fn merge(existing: &str, briefing: &str) -> String` — put `briefing` between the markers of `existing`, adding the block at the end when the file has none. Text outside the markers is returned unchanged. A block between the legacy CodeWiki markers is replaced where it stands; a file that holds both blocks keeps the new one's place and loses the legacy one, so there is never more than one.
- `pub fn apply(root: &Path, index: &Index) -> Result<Vec<String>>` — write the briefing into every target file. Returns the files that changed.

And 3 more private items with no comment.

## Depends on

- [[cw-core]] — uses `MANIFEST_DIR`, `VAULT_DIR`
- [[Gitintel Module]] — uses `hotspots`, `load`
- [[VaultMeta]] — uses `dir`, `load`
- [[Error Module]] — uses `Result`
- [[Note Module]] — uses `parse`
- [[Workflows Module]] — uses `file_name`
- [[Error]] — uses `io`
- [[Index]] — uses `Index`

## Used by

- [[cw-wiki]] — from `apply_writes_both_files_and_preserves_the_authors_text`, `briefing_routes_agents_to_the_wiki`
- [[Decisions Module (commands)]] — from `agent_docs`

## Tested by

6 tests inline in `crates/cw-wiki/src/agentdocs.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`

```sh
cargo test -p cw-wiki --lib agentdocs::
cargo test -p cw-wiki --test agentdocs
```

## What the tests protect

Two layers of tests hold the promises of the briefing.

The inline tests pin `merge`: the block is appended to a file that has none and the author's text before it stays; a second merge replaces only what lies between the markers and is stable when the briefing is the same; an empty or blank file gets just the block; markers in the wrong order destroy no text. Two tests cover the rename: a block between the old `codewiki` markers is replaced in place with the new markers, and a file that has both kinds of block ends with exactly one, the author's text around them kept.

The tests in their own file build a small vault from a fixture repository and check the whole path. The briefing starts with its heading, points to the home note, routes to a flow note and to a crate note with its summary, and leaves map notes out. It stays short. `apply` writes both files, keeps the author's text around the block, changes nothing on a second run, and rewrites the block when a crate's description changes while text added by hand beside the block survives.

Unprotected: the cut at 14 rows and the line about the rest, the hotspot list (the fixture has no history worth listing), the order of rows by kind, the closing line that names the metadata folder, and an unwritable target file.

## Gotchas

- Pipes in summaries are replaced with slashes, since a pipe would break the Markdown table cell.
- If the markers are in the wrong order (END before START), `merge` does not replace anything. It appends a new block and keeps the old text.
- Running `apply` twice with the same briefing changes nothing, so it is safe to call on every sync.
- A note with an empty summary never appears in the table.
- The legacy `codewiki` markers are only read, never written. The source says a later release removes them.
- The briefing is rebuilt from the vault, so an area note that cannot be read is skipped without an error.

## See also

- [[_index]]
- [[cw-wiki]]
