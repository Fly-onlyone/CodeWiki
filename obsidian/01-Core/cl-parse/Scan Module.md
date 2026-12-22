---
tags: [core, cl-parse, module]
---

# Scan Module

> Walk a repository and produce every fact the index needs.

## What it does

This module walks a whole repository and produces every structural fact the index stores: files, crates, symbols, edges between them, and the outside packages each file uses. `scan_repo` is the entry point. Anything that needs to know what is in the code, such as a reindex or a wiki sync, starts here. The result is a `RepoFacts` value that the [[Index]] writes to the database.

## Source

- `crates/cl-parse/src/scan.rs` — module `cl_parse::scan`

## How it works

`list_files` walks the folder with the `ignore` crate. It honors `.gitignore` and the CodeLore ignore file `.codeloreignore`, and also the older `.codewikiignore`; where both name a path, the new file wins. It skips `.git`, `target`, `node_modules` and a few more, the top-level vault folder and a Go `vendor` folder that has a `modules.txt`, and returns a sorted list. `Unlisted` answers the same question for one path without a walk, from the root ignore files only; it knows less, so "not covered" only means "may matter".

`scan_repo` is `list_files` followed by the private `scan_listed(root, paths)`, which scans exactly the paths it is given. First `Scan::read` reads every `Cargo.toml` through `parse_manifest` in [[Workspace Module]]; a broken manifest is skipped. It also prepares what some languages need from other files: TypeScript configs, Python import roots, Go modules, and a plan for C and C++.

For each file it records a path, hash, byte count and line count and parses it by language. Symbols with the same qualified name are merged or dropped: C# partial types through `merge_partial`, Go packages through `merge_package`, anything else keeps the first. C and C++ symbols are put together afterwards.

`Scan::resolve` runs `link_imports` ([[Lang Module]]), builds a [[Resolver]] and gets the edges and outside uses. `read_workflows` reads the workflow files with `parse_workflow` from [[Actions Module]].

The listing can be minutes older than the reads. `is_gone` decides whether a listed file is still there: the read fails with not found, or the path is a folder now. A gone manifest, source file or workflow is left out like a deleted file. Any other read error of a source file or manifest, such as a file another program holds open, fails the scan. A workflow that cannot be read is kept, with a `problem` in it.

## Items

- `const SKIP_DIRS: [&str; 6]` — directories never worth indexing, on top of what `.gitignore` excludes.
- [[RepoFacts]] — struct
- `pub struct WorkflowFile` — A workflow file directly in `.github/workflows`, read.
- `fn read_workflows(root: &Path, paths: &[String]) -> Vec<WorkflowFile>` — read the workflow files among `paths`, sorted by path. A file that is not text or cannot be read gets an entry with a problem.
- `fn left_the_scan(path: &str)` — note that a listed file was gone when the scan came to read it. The listing is older than the read by up to minutes on a big repository, so a file deleted meanwhile is a deleted file, not a failed scan.
- `fn is_gone(full: &Path, error: &std::io::Error) -> bool` — whether reading the listed file at `full` failed with `error` because the file is no longer there: it was deleted, or a folder took its name (a module that became a folder of modules), which Windows reports as "access is denied". Nothing else counts: a file that is locked for a moment must still fail the scan, or its wiki notes would be retired.
- `fn relative(root: &Path, path: &Path) -> Option<String>` — Repo-relative path with forward slashes.
- `const IGNORE_FILE: &str` — the file that names what CodeLore leaves out of a repository, written like a `.gitignore`.
- `const LEGACY_IGNORE_FILE: &str` — the name `IGNORE_FILE` had when CodeLore was called CodeWiki. A repository may still have one, at its root or in a folder; it is read as well, and where both name a path, `.codeloreignore` wins. A later release removes it.
- `const IGNORE_FILES: [&str; 2]` — every ignore file, the legacy one first so that the new one takes precedence over it.
- `pub struct Unlisted` — what `list_files` never lists, told from a repo-relative path alone, without a walk: the vault, a folder of `SKIP_DIRS`, a `.git` link, and what the `.codeloreignore` (or legacy `.codewikiignore`) at the root names. A change to such a path cannot change the wiki. It is not the whole of what the walk leaves out: `.gitignore`, a `.codeloreignore` in a folder below the root, Go's `vendor` and a linked worktree are not asked. A path this does not cover may therefore still be left out, so a caller that takes "not covered" for "may matter" errs on the safe side only.
- `fn is_linked_worktree(dir: &Path) -> bool` — whether `dir` is a linked git worktree: a second checkout of a repository, which a coding agent often puts inside the first (`.claude/worktrees/`). Its `.git` is a file that names its git directory, and that directory holds a `commondir`. A submodule has such a file too, but no `commondir`: it is code of its own and stays listed. A worktree whose git directory is gone is told by its place in the main checkout's.
- `pub fn list_files(root: &Path) -> Result<Vec<String>>` — list indexable files under `root`, sorted, honoring `.gitignore`. A linked worktree below `root` is left out: it holds the same code a second time.
- `fn first_seen(seen: &mut HashMap<String, usize>, qualified: &str, at: usize) -> bool` — whether `qualified` is new, and if so, note that its symbol goes at `at`.
- `pub fn scan_repo(root: &Path) -> Result<RepoFacts>` — scan the whole repository at `root`.
- `fn scan_listed(root: &Path, paths: &[String]) -> Result<RepoFacts>` — scan the files `paths` names, as the repository at `root` has them now.
- `struct Scan<'a>` — what the scan reads about the whole repository before it parses a file, and what it has gathered from the files so far.
- `fn read_crates(root: &Path, paths: &[String]) -> Result<Vec<CrateInfo>>` — the crates of the repository, from its `Cargo.toml` files.
- `fn read_go_modules(root: &Path, paths: &[String]) -> GoBuild` — the Go modules of the repository name the packages inside them, and what they require tells which imports leave the repository.
- `fn read_go_names(root: &Path, paths: &[String]) -> HashMap<String, String>` — the names the Go packages give themselves tell what an import is called.

And 8 more items.

## Depends on

- [[Lang Module]] — uses `GoBuild`, `link_imports`, `nuget_ids`, `resolve_ts_import`
- [[Model Module]] — uses `Edge`, `EdgeKind`, `FileRecord`
- [[Actions Module]] — uses `MAX_WORKFLOW_BYTES`, `parse_workflow`, `too_large`
- [[Language]] — uses `Language`, `from_path`, `is_c_family`
- [[JsRepo]] — uses `JsRepo`, `read`, `resolve_import`
- [[Resolver]] — uses `new`, `visit_all_globs`, `with_crates`
- [[C Module]] — uses `CInput`, `parse_c`
- [[Go Module]] — uses `package_name`, `parse_go`

## Used by

- [[cl-wiki]] — from `an_integration_note_says_what_is_taken_and_at_which_version`, `checks_only_the_agents_sections_of_an_explained_note`, `reports_documentation_drift_and_coverage`, `run`
- [[Workflows Module]] — from `a_command_points_at_units_and_files`, `a_working_directory_is_where_the_commands_of_a_step_start`, `the_view_finds_actions_called_workflows_and_dependabot`
- [[Resolve Module]] — from `the_indexed_scan_of_this_repository_matches_the_full_one`
- [[Git Module]] — from `vault_is_behind`
- [[Manifests Module]] — from `a_description_found_once_is_kept_in_the_vault`
- [[Render Module]] — from `the_functions_of_each_note_are_the_ones_a_pass_over_all_symbols_finds`
- [[Service Module]] — from `reindex`
- [[Testmap Module]] — from `the_files_of_a_go_package_share_one_list_of_direct_tests`

## Tested by

38 tests inline in `crates/cl-parse/src/scan.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`

```sh
cargo test -p cl-parse --lib scan::tests::c_cpp::
cargo test -p cl-parse --lib scan::tests::csharp::
cargo test -p cl-parse --lib scan::tests::go::
cargo test -p cl-parse --lib scan::tests::js_ts::
cargo test -p cl-parse --lib scan::tests::jvm::
cargo test -p cl-parse --lib scan::tests::
cargo test -p cl-parse --lib scan::tests::python::
cargo test -p cl-parse --lib scan::tests::removed::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The tests in `crates/cl-parse/src/scan/tests/`, one file per language group, write fixture repositories into temporary folders and run `scan_repo`, `scan_listed` or `list_files` on them. They are the broadest tests of the parser crate, because they cross every language and the resolver.

In a test build, `scan_repo` can resolve a second time with the glob search switched to visit every glob target, and it asserts that both runs give the same edges and outside uses. That proves the glob index of the [[Resolver]] changes no answer.

They hold in place:

- What the walk lists: files named by an ignore file, the vault at the root, `target`, `node_modules` and similar are left out; a nested folder called `obsidian` is kept. `Unlisted::covers` never covers a path the walk lists.
- A Rust fixture with two crates gives the right crates, symbols, doc text, edges with confidence and outside uses. Scanning twice gives the same facts.
- Per language, names, packages and imports link, and clean fixtures leave `files_with_errors` empty.
- Workflow files are found only directly in `.github/workflows`, come back in path order, and a size verdict is the same in LF and CRLF form.
- A listing older than the files: a source file, a manifest and a workflow that are gone, or replaced by a folder, are left out, and no record names them. A file another program holds open still fails the scan; that test runs only on Windows.

Left unprotected: the source size limit, non-UTF-8 source files, a nested ignore file, the legacy ignore file beside the new one, and a file that vanishes between the size check and the read.

## Gotchas

- A file above 1.5 MB, or one that is not valid UTF-8, is recorded but not parsed. Large files get an empty hash and zero lines.
- When two symbols share a qualified name (overloads, `#[cfg]` twins, inline and file modules, the files of one Java package), only the first is kept. The exceptions are C# partial types and Go packages, which are merged.
- A Go package stands for its first file that is not a test file, with the first doc comment any file has above `package`.
- `Unlisted::covers` does not know `.gitignore`, an ignore file in a folder below the root or Go's `vendor`. Never treat "not covered" as proof that a path is indexed.
- The legacy `.codewikiignore` is still read, and `.codeloreignore` wins where both name a path. A later release drops the old name.
- Rust files get their module symbol from the scanner, with the file's `//!` doc as its text. The other languages' parsers add their own.
- A file with syntax errors still gives facts, and is listed in `files_with_errors`.
- A read error on a source file or a manifest stops the whole scan. Only a file that is gone is skipped.
- JavaScript is parsed with the TSX grammar.
- A C or C++ file with no module in the plan, such as vendored code, is not parsed at all.
- `scripts/sync-scale.ps1` matches the wording of the timing line with a regular expression, so rewording it means changing the script too. The script also fails when a first sync logs the line twice.

## See also

- [[_index]]
- [[cl-parse]]
