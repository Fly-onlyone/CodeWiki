---
tags: [core, cw-parse, module]
---

# Scan Module

> Walk a repository and produce every fact the index needs.

## What it does

This module walks a whole repository and produces every structural fact the index stores: files, crates, symbols, edges between them, and the outside packages each file uses. `scan_repo` is the entry point. Anything that needs to know what is in the code, such as a reindex or a wiki sync, starts here. The result is a `RepoFacts` value that the [[Index]] writes to the database.

## Source

- `crates/cw-parse/src/scan.rs` — module `cw_parse::scan`

## How it works

`list_files` walks the folder with the `ignore` crate. It honors `.gitignore` and a `.codewikiignore` file, skips `.git`, `target`, `node_modules` and a few more, skips the top-level vault folder and a Go `vendor` folder that has a `modules.txt`, and returns a sorted list.

`Unlisted` answers the same question for one path without a walk. `covers` says whether a repo-relative path is a `.git` entry, inside the vault, inside a skipped folder, or named by the root `.codewikiignore`. A caller uses it to tell that a changed path cannot change the wiki. It knows less than the walk, so "not covered" only means "may matter".

`scan_repo` first reads every `Cargo.toml` through `parse_manifest` in [[Workspace Module]]; a broken manifest is skipped. Then it prepares what some languages need from other files: the TypeScript configs (`JsRepo`), the Python import roots (`PythonRoots`), the Go modules, and a plan for C and C++ (`CPlan`).

For each file it records a path, hash, byte count and line count and parses it by language. Symbols that share a qualified name are merged or dropped: C# partial types go through `merge_partial`, Go packages through `merge_package`, and anything else keeps the first. C and C++ symbols are put together afterwards, because a declaration and its definition stand in different files.

Then `link_imports` ([[Lang Module]]) sorts out Python, Java, Kotlin, C# and Go imports, a [[Resolver]] is built, and `resolve` returns the edges and outside uses.

`read_workflows` picks the `.yml` and `.yaml` files directly in `.github/workflows` and reads each with `parse_workflow` from [[Actions Module]]. It judges the size before decoding, counting each `\r\n` as one byte, so a file gets one verdict in either line ending. A file that is too large, not UTF-8 or unreadable gets an entry with a problem sentence. Entries are sorted by path.

## Items

- `const SKIP_DIRS: [&str; 6]` — directories never worth indexing, on top of what `.gitignore` excludes.
- [[RepoFacts]] — struct
- `pub struct WorkflowFile` — A workflow file directly in `.github/workflows`, read.
- `fn is_workflow_path(path: &str) -> bool` — whether `path` is a `.yml` or `.yaml` file directly in `.github/workflows`.
- `fn read_workflows(root: &Path, paths: &[String]) -> Vec<WorkflowFile>` — read the workflow files among `paths`, sorted by path. A file that is not text or cannot be read gets an entry with a problem.
- `fn left_the_scan(path: &str)` — note that a listed file was gone when the scan came to read it. The listing is older than the read by up to minutes on a big repository, so a file deleted meanwhile is a deleted file, not a failed scan. Only "not found" counts: a file that is locked for a moment must still fail the scan, or its wiki notes would be retired.
- `fn counted_size(bytes: &[u8]) -> usize` — the size of `bytes` with every `\r\n` counted as one byte.
- `fn relative(root: &Path, path: &Path) -> Option<String>` — Repo-relative path with forward slashes.
- `const IGNORE_FILE: &str` — the file that names what CodeWiki leaves out of a repository, written like a `.gitignore`.
- `pub struct Unlisted` — what `list_files` never lists, told from a repo-relative path alone, without a walk: the vault, a folder of `SKIP_DIRS`, a `.git` link, and what the `.codewikiignore` at the root names. A change to such a path cannot change the wiki. It is not the whole of what the walk leaves out: `.gitignore`, a `.codewikiignore` in a folder below the root and Go's `vendor` are not asked. A path this does not cover may therefore still be left out, so a caller that takes "not covered" for "may matter" errs on the safe side only.
- `pub fn list_files(root: &Path) -> Result<Vec<String>>` — list indexable files under `root`, sorted, honoring `.gitignore`.
- `fn merge_partial(first: &mut Symbol, part: &Symbol)` — the parts of a C# partial type are one symbol. The part that says most about it stands for it: the one with the documentation comment, then the one that lists the base types. What another part carries, its attributes and a comment the first lacks, is added.
- `fn first_seen(seen: &mut HashMap<String, usize>, qualified: &str, at: usize) -> bool` — whether `qualified` is new, and if so, note that its symbol goes at `at`.
- `fn merge_package(symbols: &mut [Symbol], at: usize, part: &Symbol)` — the parts of a Go package are one module. The file that stands for it is the first one that is not a test file, and its documentation is the first comment any file of the package has above its `package` clause.
- `pub fn scan_repo(root: &Path) -> Result<RepoFacts>` — scan the whole repository at `root`.
- `fn scan_listed(root: &Path, paths: &[String]) -> Result<RepoFacts>` — scan the files `paths` names, as the repository at `root` has them now.
- `struct Scan<'a>` — what the scan reads about the whole repository before it parses a file, and what it has gathered from the files so far.
- `fn read_crates(root: &Path, paths: &[String]) -> Result<Vec<CrateInfo>>` — the crates of the repository, from its `Cargo.toml` files.
- `fn read_go_modules(root: &Path, paths: &[String]) -> GoBuild` — the Go modules of the repository name the packages inside them, and what they require tells which imports leave the repository.
- `fn read_go_names(root: &Path, paths: &[String]) -> HashMap<String, String>` — the names the Go packages give themselves tell what an import is called.

And 4 more items.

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

- [[cw-wiki]] — from `an_integration_note_says_what_is_taken_and_at_which_version`, `checks_only_the_agents_sections_of_an_explained_note`, `reports_documentation_drift_and_coverage`, `run`
- [[Workflows Module]] — from `a_command_points_at_units_and_files`, `a_working_directory_is_where_the_commands_of_a_step_start`, `the_view_finds_actions_called_workflows_and_dependabot`
- [[Resolve Module]] — from `the_indexed_scan_of_this_repository_matches_the_full_one`
- [[Git Module]] — from `vault_is_behind`
- [[Manifests Module]] — from `a_description_found_once_is_kept_in_the_vault`
- [[Service Module]] — from `reindex`
- [[Units Module]] — from `discovery`
- [[RepoFacts]] — from `RepoFacts`

## Tested by

35 tests inline in `crates/cw-parse/src/scan.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`

```sh
cargo test -p cw-parse --lib scan::tests::c_cpp::
cargo test -p cw-parse --lib scan::tests::csharp::
cargo test -p cw-parse --lib scan::tests::go::
cargo test -p cw-parse --lib scan::tests::js_ts::
cargo test -p cw-parse --lib scan::tests::jvm::
cargo test -p cw-parse --lib scan::tests::
cargo test -p cw-parse --lib scan::tests::python::
cargo test -p cw-parse --lib scan::tests::removed::
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test testmap
```

## What the tests protect

The tests in `crates/cw-parse/src/scan/tests/`, one file per language group, write fixture repositories into temporary folders and run `scan_repo` or `list_files` on them. They are the broadest tests of the parser crate, because they cross every language and the resolver.

In a test build, `scan_repo` can resolve a second time with the glob search switched to visit every glob target (`COMPARE_WITH_FULL_GLOBS`), and it asserts that both runs give the same edges and outside uses. A fixture that turns this on proves that the glob index of the [[Resolver]] changes no answer.

They hold in place:

- What the walk lists: files named by `.codewikiignore`, the vault at the root, `target`, `node_modules` and similar are left out, and a nested folder called `obsidian` or a file called `target` is kept. `Unlisted::covers` never covers a path the walk lists.
- A Rust fixture with two crates gives the right crates, symbols, doc text, edges with confidence, and the outside use of `serde`.
- Scanning twice gives the same facts.
- Per language, names, packages and imports link, and clean fixtures leave `files_with_errors` empty.
- Names do not match across languages, and a call edge keeps its first place.
- Workflow files are found only directly in `.github/workflows` with a `.yml` or `.yaml` ending, come back in path order, and a non-UTF-8 file gets a problem. A file over the size limit gets the same sentence in LF and CRLF form.

The `cw-wiki` tests use `scan_repo` only to feed the wiki. The health tests scan small fixture crates, and one writes a `.gitignore` with `dist/` to check that skipped build output is not reported as drift.

Left unprotected: the source size limit, non-UTF-8 source files, and the whole-scan failure on one unreadable file. A nested ignore file is not covered.

## Gotchas

- A file above 1.5 MB, or one that is not valid UTF-8, is recorded but not parsed. Large files get an empty hash and zero lines.
- When two symbols share a qualified name (overloads, `#[cfg]` twins, inline and file modules, the files of one Java package), only the first is kept. The exceptions are C# partial types and Go packages, which are merged.
- A Go package stands for its first file that is not a test file, with the first doc comment any file has above `package`.
- `Unlisted::covers` does not know `.gitignore`, a nested `.codewikiignore` or Go's `vendor`. Never treat "not covered" as proof that a path is indexed.
- Rust files get their module symbol from the scanner, with the file's `//!` doc as its text. The other languages' parsers add their own.
- A file with syntax errors still gives facts, and is listed in `files_with_errors`.
- A read error on one file stops the whole scan, because the error is returned, not skipped.
- JavaScript is parsed with the TSX grammar.
- A C or C++ file with no module in the plan, such as vendored code, is not parsed at all.

## See also

- [[_index]]
- [[cw-parse]]
