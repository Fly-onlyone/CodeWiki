---
tags: [core, cl-wiki, module]
---

# Gitintel Module

> Git intelligence: what history says about each file.

## What it does

History tells which files are risky to touch. This module mines `git log` for churn, authors, bus factor (how few people know a file) and files that usually change together. It combines them with the dependency graph into a risk score for one file or a whole change. Agents and reviewers read the score before editing.

## Source

- `crates/cl-wiki/src/gitintel.rs` — module `cl_wiki::gitintel`

## How it works

`mine` runs `git log --no-merges --numstat -M` over the last 3000 commits and parses it. Per file it counts commits, lines changed, last change time and commits per author. Rename notation is resolved so history follows the new path. Binary files count as one changed line.

`analyze` then derives:

- Owners, sorted by commit count. The bus factor is the smallest number of top authors whose commits exceed half.
- Partners: pairs of files in the same commit. Commits touching fewer than 2 or more than 30 files are ignored (bulk edits). A pair needs at least 3 co-changes. Strength is together count divided by the commits of the rarer file. At most 8 partners are kept per file.

`save` stores the result as JSON in the index, and `load` reads it back (empty if absent or unreadable).

`hotspots` scores each file as commits times the log of its line count, scaled so the top file is 100.

`dependents_by_file` builds reverse dependencies between files from plain slices of symbols and edges, so it works on a fresh scan or the index. Import edges link files directly; call, reference and implement edges link the files of their two symbols. Where two symbols share a qualified name, the first stands. `blast_radius` walks the result breadth first.

`file_risk` adds points to a 0 to 100 score: up to 40 for reach, up to 35 for churn against the busiest file, 15 for a single author with at least 5 commits, 10 for a partner with strength 0.6 or more. Levels: low to 34, medium to 64, high above. `change_risk` takes the riskiest file, adds a breadth term and up to 15 points for partners missing from the change. `working_tree_changes` lists changed and untracked files with `git status`.

## Items

- `pub const META_KEY: &str` — meta key under which the mined history is cached in the index.
- `pub struct Owner` — public struct; used by `FileHistory`, `analyze`.
- `pub struct Partner` — public struct; used by `ChangeRisk`, `FileHistory`, `analyze`, `change_risk`.
- `pub struct FileHistory` — public struct; used by `FileRisk`, `GitIntel`, `analyze`.
- `pub struct GitIntel` — public struct; used by `analyze`, `build`, `change_risk`, `file_risk` and 5 more.
- `pub fn mine(root: &Path) -> GitIntel` — mine history for the repository at `root`. Returns empty data outside a git repository.
- `pub fn save(index: &Index, intel: &GitIntel) -> Result<()>` — store mined history in the index.
- `pub fn load(index: &Index) -> Result<GitIntel>` — load mined history from the index; empty when none was stored.
- `pub struct Hotspot` — public struct; used by `WorkspaceRepo`, `hotspots`.
- `pub fn hotspots(index: &Index, intel: &GitIntel, limit: usize) -> Result<Vec<Hotspot>>` — files that are both large and frequently changed, highest first. These are where defects concentrate and where refactoring pays off.
- `dependents_by_file` — File-level reverse dependencies: file -> files that depend on it, from the symbols and edges of a scan or of the index. A qualified name is one symbol; where two share it, the first stands, as the index keeps it.
- `pub struct BlastRadius` — public struct; used by `blast_radius`.
- `pub fn blast_radius(index: &Index, path: &str) -> Result<BlastRadius>` — files affected if `path` changes its behavior.
- `pub enum RiskLevel` — public enum; used by `ChangeRisk`, `FileRisk`, `level`.
- `pub struct FileRisk` — public struct; used by `ChangeRisk`, `file_risk`.
- `fn level(score: u32) -> RiskLevel` — private function, returns `RiskLevel`; called by `change_risk`, `file_risk`.
- `pub fn file_risk(index: &Index, intel: &GitIntel, path: &str) -> Result<FileRisk>` — risk of changing one file: how often it changes, how many people know it, and how much depends on it.
- `pub struct ChangeRisk` — public struct; used by `change_risk`.
- `pub fn working_tree_changes(root: &Path) -> Vec<String>` — paths changed in the working tree relative to `HEAD`, including untracked files.
- `pub fn change_risk(index: &Index, intel: &GitIntel, changed: &[String]) -> Result<ChangeRisk>` — risk of a set of changed files taken together.

And 8 more items.

## Depends on

- [[Index]] — uses `Index`, `edges`, `files`, `meta`
- [[Error Module]] — uses `Result`
- [[Model Module]] — uses `Edge`
- [[Git Module]] — uses `READ_ONLY`
- [[Error]] — uses `external`
- [[Symbol]] — uses `Symbol`

## Used by

- [[Analysis Module (api)]] — from `blast_radius`, `change_risk`, `file_risk`, `history`
- [[Workspace Module (cl-server)]] — from `WorkspaceRepo`, `summarize`
- [[Decisions Module]] — from `build`, `list`
- [[Analysis Module]] — from `hotspots`, `risk`
- [[Agentdocs Module]] — from `render`
- [[Coverage Module]] — from `report`
- [[Refactor Module]] — from `load`
- [[Service Module]] — from `reindex`

## Tested by

5 tests inline in `crates/cl-wiki/src/gitintel.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/git.rs`, `crates/cl-wiki/tests/gitintel.rs`

```sh
cargo test -p cl-wiki --lib gitintel::
cargo test -p cl-wiki --test git
cargo test -p cl-wiki --test gitintel
```

## What the tests protect

The inline tests pin the parsing and the arithmetic with hand-made data: the numstat log is parsed, rename notation is resolved, owners, bus factor and coupling are computed, bulk commits create no coupling, and score ranges map to risk levels.

The tests in `crates/cl-wiki/tests/gitintel.rs` build a real git repository with several authors and commits, then check the promises a user sees: history is mined and hotspots are ranked, the blast radius follows dependents, a file's risk explains itself, a change's risk flags partners the change forgot and reads the working tree, and everything works, with empty history, when there is no git.

One test in `crates/cl-wiki/tests/git.rs` holds that `working_tree_changes` never writes the git index, even when git has something to refresh. It only calls it on an unchanged tree, so it checks no listing.

Left unprotected: the exact weights of the risk score are tested only through a few fixtures, so a small shift in them may go unnoticed. No test checks the cap of 3000 commits, and none aims at the rule that two symbols with one qualified name keep the first.

## Gotchas

- Only the last 3000 commits are read, so old history does not count.
- Outside a git repository `mine` returns empty data, and every file then reads as having no history.
- `working_tree_changes` includes untracked files and reads the new name of a rename. It must keep `--no-optional-locks`: a `git status` that takes the lock of the index makes a commit made at that moment fail.
- Missing partners need strength 0.5 or more, a looser test than the 0.6 used for the score.
- `dependents_by_file` is not tied to the index: pass it the symbols and edges you want. A file that depends on itself is not counted.

## See also

- [[_index]]
- [[cl-wiki]]
