---
tags: [core, cw-wiki, module]
---

# Service Module

> High-level operations shared by the CLI, the server and the MCP tools.

## What it does

The entry points for the main jobs of CodeWiki: open the index of a repository, rebuild it from the code, load the notes into search, and bring index and vault up to date in one call. The CLI, the server and the MCP tools all go through here, so they behave the same. The index is a cache. The code and the vault in the repository are the truth.

## Source

- `crates/cw-wiki/src/service.rs` — module `cw_wiki::service`

## How it works

`open_index` and `open_index_in` open the index file for a repository, then call `built`. If the `built` meta key is missing, the index was never filled, so `built` runs `reindex` and, when a vault folder exists, `index_notes`. Otherwise a new data folder or a schema change would leave an empty index, and every query would answer as if the repository had nothing in it.

`reindex` scans the repository, computes graph metrics, and replaces facts and metrics in the index. It sets the `built` key, writes search documents for symbols and files, refreshes their vectors, records the head commit, and saves mined git data. It does not touch notes. A lap timer times each stage, and one Info line ends the function.

`index_notes` reads the notes listed in the vault metadata and replaces the note documents. It leaves out notes that wait to be retired. A note kept by its owner as history stays findable. An unreadable note file is skipped. The body of each document is `search_text` of the note: every mermaid block, fences included, is dropped, because a diagram's node names and arrows are no words of the note. An unclosed block takes the rest of the text.

`update` (or `update_in` with an explicit data folder) is the full run. `run_update` opens the index with `Index::open`, not through `built`: the update scans and indexes the notes itself, and going through `built` would scan a never-built index and then scan again. So a first sync scans once. It then runs `reindex`, reads the metrics back, generates the vault notes with `generate_with`, and indexes the notes. `update_in` times the run and logs a summary of written, proposed, removed and kept notes, or a warning on failure. `is_stale` compares the commit the vault was made at with the current head.

## Items

- `pub const META_COMMIT: &str` — meta key holding the commit the index was last built from.
- `pub fn open_index(root: &Path) -> Result<Index>` — open the index of the repository at `root` in the default data directory.
- `pub fn open_index_in(data_dir: &Path, root: &Path) -> Result<Index>` — open the index of the repository at `root` under `data_dir`.
- `pub fn open_existing_index_in(data_dir: &Path, root: &Path) -> Result<Option<Index>>` — open the index of the repository at `root` under `data_dir` when it has been built; `None` when there is none yet. Unlike `open_index_in` this never scans the repository: work that only wants to add to an index, as embedding its documents again does, must not build one as a side effect.
- `pub const DOCUMENT_KINDS: [&str; 3]` — the kinds of search document an index holds: `reindex` writes symbols and files, `index_notes` the notes.
- `const META_BUILT: &str` — meta key set once the index has been filled from the repository.
- `fn built(root: &Path, mut index: Index) -> Result<Index>` — fill an index that has never been built. The index is a cache: a new data directory, or a schema change, leaves it empty while the vault already exists, and every query would then answer as if the repository were empty.
- `pub fn reindex(root: &Path, index: &mut Index) -> Result<RepoFacts>` — scan the repository and rewrite the structural index. Notes are not touched.
- `fn search_text(note: &str) -> String` — A note's text as the search index holds it: without the source of its diagrams. A diagram is drawn, not read: its node names and arrows (`w1["ci.yml"]`, `e0 --> w1`) are no words of the note, and a snippet cut from them stood as raw text on the Search page. The fence lines go with the source; every other line stays as it is.
- `pub fn index_notes(root: &Path, index: &mut Index) -> Result<usize>` — load every vault note into the search index.
- `pub fn update(root: &Path) -> Result<Report>` — bring index and vault up to date with the working tree.
- `pub fn update_in(data_dir: &Path, root: &Path) -> Result<Report>` — `update` with an explicit data directory.
- `pub fn is_stale(root: &Path) -> Result<bool>` — true when code was committed after the vault was last generated.

And 1 more private item with no comment.

## Depends on

- [[Index]] — uses `Index`, `meta`, `metrics`, `open`
- [[Paths Module]] — uses `data_dir`, `index_path`, `index_path_in`
- [[Git Module]] — uses `head_commit`, `vault_is_behind`
- [[Gitintel Module]] — uses `mine`, `save`
- [[cw-core]] — uses `VAULT_DIR`
- [[cw-index]] — uses `replace_documents`
- [[Error Module]] — uses `Result`
- [[Scan Module]] — uses `scan_repo`

## Used by

- [[cw-wiki]] — from `a_healthy_repository_gets_no_suggestions`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `an_index_that_was_never_built_is_not_opened`, `apply_writes_both_files_and_preserves_the_authors_text`
- [[Analysis Module]] — from `dead_code`, `doc_drift`, `health`, `hotspots`
- [[Commands Module (commands)]] — from `reindex`, `search`, `status`, `symbol`
- [[Decisions Module (commands)]] — from `agent_docs`, `decisions`, `why`
- [[Testing Module]] — from `coverage`, `impacted_tests`, `tests`
- [[Repos Module (api)]] — from `approve_everything`, `reindex_repo`, `run_update`
- [[Review Module (api)]] — from `approve_proposal`, `decide_proposals`, `review_proposal`
- [[Embed Job Module]] — from `after_update`, `embed_repo`, `resume`

## Tested by

3 tests inline in `crates/cw-wiki/src/service.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/agents.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/contracts.rs`, `crates/cw-wiki/tests/coverage.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/gitintel.rs`
- and 7 more

```sh
cargo test -p cw-wiki --lib service::
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test contracts
cargo test -p cw-wiki --test coverage
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test gitintel
```

## What the tests protect

Almost every integration test of the crate builds a fixture repository and calls `reindex` or `update` first, so the service runs all the time as set-up. What the tests then pin down is that its results are usable: the index holds the facts, edges, metrics, git history, decisions, coverage and notes that later queries read.

The three tests inside `crates/cw-wiki/src/service.rs` check two things. One counts scans: the first `update_in` on a fresh repository scans once and leaves a built index with files and notes, and `open_index_in` on a never-built index still fills it, with one scan. The others check `search_text`: a diagram's source goes with its fences while prose and other code blocks stay, an unclosed diagram takes the rest, and a note without one is kept whole.

The health tests index small Rust crates and expect dead code, cycles and file scores from the index. One checks that a guessed call is stored as a low-confidence edge.

The briefing tests show the freshness rules around `is_stale`: a wiki missing, behind or up to date, a folder without git not called stale, a linked worktree judged from the main checkout, and a note that waits to be retired not counted and not searchable after `index_notes`. A test shows that a never-built index is not opened as an empty one by the background job path. The embed job tests run `update` and the embedding after it. The server's agents tests use `update_in` once to make a wiki.

Left unprotected: `reindex` and `index_notes` as separate steps, the early `built` key after a later failure, the summary `update_in` logs, and a vault folder that cannot be read.

## Gotchas

- `open_existing_index_in` never builds anything. It returns `None` when the index file is missing or was never built. Background jobs such as embedding use it, so they cannot start a repository scan by accident.
- `reindex` does not index notes and `index_notes` does not scan code. After changing both you need both calls, or `update`.
- The `built` key is set early in `reindex`, right after facts and metrics are stored. A later failure, such as in the vector refresh or git mining, may leave the index marked as built with search documents missing.
- A note waiting to be retired is not searchable after `index_notes`, even though its file is still in the vault.
- A diagram's source is not search text, so a search never finds a note by a node name that only its diagram holds. Only blocks fenced as `mermaid` are dropped.
- Vector refresh runs inside `reindex` and `index_notes`, and a slow model can make them take minutes unless an inline budget is set.
- The scan inside `reindex` leaves out a listed file that was deleted, or replaced by a folder, while it ran, instead of failing. Any other read error still fails the scan, so a file locked for a moment does not retire its notes.
- `scripts/sync-scale.ps1` parses the stage lines this module logs ("indexed N files and M symbols ...", "indexed N notes ..."). Rewording one breaks the sweep's stage judgment, not the sync.

## See also

- [[_index]]
- [[cw-wiki]]
