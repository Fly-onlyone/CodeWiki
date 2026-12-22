---
tags: [core, cl-wiki, module]
---

# Service Module

> High-level operations shared by the CLI, the server and the MCP tools.

## What it does

The Service Module holds the few high-level operations that the CodeLore command line, the backend server and the MCP tools all call. It opens a repository's search index, rebuilds the index from the code, loads the vault's notes into the index, and runs the full update that brings index and wiki up to date with the working tree. It also says whether the wiki is behind the code.

It holds no logic of its own about parsing or note writing. It calls the scanner, the graph analysis, the note generator and the git helpers in the right order, and logs one timing line for each stage.

## Source

- `crates/cl-wiki/src/service.rs` — module `cl_wiki::service`

## How it works

`reindex` scans the repository, computes metrics, replaces the facts and metrics in the index, then rebuilds the `symbol` and `file` search documents. It then refreshes the vectors for search by meaning, records the head commit, and saves what git history says.

`index_notes` does the same for the `note` documents: it reads every note the vault manifest lists, except notes waiting to be retired. It strips the source of ```mermaid diagrams from the text first, so a search snippet never shows node names and arrows.

`index_note` indexes one note after a write that changed no other. It loads the manifest, replaces that note's document, or removes it when the vault no longer has the note, and refreshes its vector with `refresh_one`. The server uses it for a saved note, so that agents which submit one note after another do not each pay for reading the whole vault (issue 36).

`update_in` opens the index without the first-build path, runs `reindex`, generates the notes with the package machine, and then calls `index_notes`. That order matters: a first sync scans once, not twice.

`open_index_in` builds an index that was never built (the `built` meta key is missing) by running `reindex` and, when a vault folder exists, `index_notes`. `open_existing_index_in` never builds: it returns nothing when the file or the `built` key is missing, which suits work that only adds to an index, such as the embedding job. `DOCUMENT_KINDS` names the three document kinds.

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
- `fn note_document(vault: &Path, entry: &cl_vault::NoteEntry) -> Option<Document>` — what the search index holds of a note; `None` for one it leaves out: a note whose file cannot be read, and one that waits to be retired, which describes nothing and is on its way out. One its owner chose to keep as history stays findable.
- `pub fn index_note(root: &Path, index: &mut Index, path: &str) -> Result<()>` — bring the search index up to date with the one note at the vault path `path`, after a write that changed no other. `index_notes` reads and writes every note of the vault, which agents that submit one note after another would each pay for, one behind the other (issue 36).
- `pub fn index_notes(root: &Path, index: &mut Index) -> Result<usize>` — load every vault note into the search index.
- `pub fn update(root: &Path) -> Result<Report>` — bring index and vault up to date with the working tree.
- `pub fn update_in(data_dir: &Path, root: &Path) -> Result<Report>` — `update` with an explicit data directory.
- `pub fn is_stale(root: &Path) -> Result<bool>` — true when code was committed after the vault was last generated.

And 1 more private item with no comment.

## Depends on

- [[Index]] — uses `Index`, `meta`, `metrics`, `open`
- [[Paths Module]] — uses `data_dir`, `index_path`, `index_path_in`
- [[cl-index]] — uses `replace_document`, `replace_documents`
- [[Git Module]] — uses `head_commit`, `vault_is_behind`
- [[Gitintel Module]] — uses `mine`, `save`
- [[Semantic Module]] — uses `refresh`, `refresh_one`
- [[cl-core]] — uses `VAULT_DIR`
- [[Error Module]] — uses `Result`

## Used by

- [[cl-wiki]] — from `a_healthy_repository_gets_no_suggestions`, `a_note_that_waits_to_be_retired_is_no_note_of_the_wiki`, `an_index_that_was_never_built_is_not_opened`, `apply_writes_both_files_and_preserves_the_authors_text`
- [[Analysis Module]] — from `dead_code`, `doc_drift`, `health`, `hotspots`
- [[Commands Module (commands)]] — from `reindex`, `search`, `status`, `symbol`
- [[cl-server]] — from `a_note_written_while_the_job_embeds_gets_the_vector_of_its_new_text`, `a_vault_written_after_its_list_was_read_moves_notes_rev`, `waits`
- [[Repos Module (api)]] — from `approve_everything`, `reindex_repo`, `run_update`
- [[Review Module (api)]] — from `approve_proposal`, `decide_proposals`, `review_proposal`
- [[Embed Job Module]] — from `after_update`, `embed_repo`, `resume`
- [[Decisions Module (commands)]] — from `agent_docs`, `decisions`, `why`

## Tested by

4 tests inline in `crates/cl-wiki/src/service.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/agents.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/gitintel.rs`
- and 7 more

```sh
cargo test -p cl-wiki --lib service::
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test contracts
cargo test -p cl-wiki --test coverage
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test gitintel
```

## What the tests protect

Unit tests in the module count scans: the first sync of a repository scans once, and a query on an index that was never built fills it with one scan. They check that indexing one note finds its new text, leaves every other document as it was, and accepts a path the vault does not have without adding a document. They also pin the diagram rule: a diagram goes with its fences, other code blocks stay, a diagram left open takes the rest of the note.

The server tests rely on the update to make notes findable: the words of a note an agent has just saved are found by a search at once, and a later update leaves the explained note alone. The embedding job tests use `open_existing_index_in` and `DOCUMENT_KINDS` to check which documents still wait for a vector, and that a note saved while the job runs ends with the vector of its new text.

The cl-wiki tests for contracts, coverage and git history build their fixtures through `reindex` on an in-memory index, including a repository with no history.

Unprotected: in the files listed here, `is_stale` is asserted only for a fresh wiki, and nothing checks that a note waiting to be retired leaves the index after a single-note write.

## Gotchas

- The index is a cache. A new data folder or a schema change leaves it empty while the vault exists, so every open that finds no `built` key rebuilds it. A query can therefore be slow once.
- Do not use `open_index_in` where a scan as a side effect is wrong; use `open_existing_index_in`.
- `index_note` is only for a write that changed no other note. After anything else, use `index_notes`.
- A note waiting to be retired is left out of search; a note its owner kept as history stays findable.
- A file deleted while the scan runs is logged and left out of the facts, not a failure. Any other read error, such as a file locked for a moment, fails the scan, so the wiki notes of that file are not retired by mistake.
- Embedding in `reindex` uses the process's embedder, and the background job embeds again with its own, so tests call the setup that selects the word-form embedder before they run an update.

## See also

- [[_index]]
- [[cl-wiki]]
