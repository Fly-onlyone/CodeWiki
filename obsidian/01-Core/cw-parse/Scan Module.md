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

- `const MAX_SOURCE_BYTES: u64` — files larger than this are recorded but not read as source.
- `const SKIP_DIRS: [&str; 6]` — directories never worth indexing, on top of what `.gitignore` excludes.
- `pub struct RepoFacts` — public struct; used by `Index::replace_facts`, `Repo`, `Repo::at`, `Repo::build` and 13 more.
- `pub struct WorkflowFile` — A workflow file directly in `.github/workflows`, read.
- `fn is_workflow_path(path: &str) -> bool` — whether `path` is a `.yml` or `.yaml` file directly in `.github/workflows`.
- `fn read_workflows(root: &Path, paths: &[String]) -> Vec<WorkflowFile>` — read the workflow files among `paths`, sorted by path. A file that is not text or cannot be read gets an entry with a problem.
- `fn counted_size(bytes: &[u8]) -> usize` — the size of `bytes` with every `\r\n` counted as one byte.
- `fn relative(root: &Path, path: &Path) -> Option<String>` — Repo-relative path with forward slashes.
- `const IGNORE_FILE: &str` — the file that names what CodeWiki leaves out of a repository, written like a `.gitignore`.
- `pub struct Unlisted` — what `list_files` never lists, told from a repo-relative path alone, without a walk: the vault, a folder of `SKIP_DIRS`, a `.git` link, and what the `.codewikiignore` at the root names. A change to such a path cannot change the wiki. It is not the whole of what the walk leaves out: `.gitignore`, a `.codewikiignore` in a folder below the root and Go's `vendor` are not asked. A path this does not cover may therefore still be left out, so a caller that takes "not covered" for "may matter" errs on the safe side only.
- `pub fn list_files(root: &Path) -> Result<Vec<String>>` — list indexable files under `root`, sorted, honoring `.gitignore`.
- `fn inner_doc(source: &str) -> String` — leading `//!` documentation of a file.
- `fn merge_partial(first: &mut Symbol, part: &Symbol)` — the parts of a C# partial type are one symbol. The part that says most about it stands for it: the one with the documentation comment, then the one that lists the base types. What another part carries, its attributes and a comment the first lacks, is added.
- `fn first_seen(seen: &mut HashMap<String, usize>, qualified: &str, at: usize) -> bool` — whether `qualified` is new, and if so, note that its symbol goes at `at`.
- `fn merge_package(symbols: &mut [Symbol], at: usize, part: &Symbol)` — the parts of a Go package are one module. The file that stands for it is the first one that is not a test file, and its documentation is the first comment any file of the package has above its `package` clause.
- `pub fn scan_repo(root: &Path) -> Result<RepoFacts>` — scan the whole repository at `root`.

And 1 more private item with no comment.

## Depends on

- [[Lang Module]] — uses `link_imports`, `nuget_ids`, `resolve_ts_import`, `ts_module`
- [[Resolver]] — uses `new`, `resolve`, `visit_all_globs`, `with_crates`
- [[Actions Module]] — uses `MAX_WORKFLOW_BYTES`, `parse_workflow`, `too_large`
- [[Model Module]] — uses `Edge`, `FileRecord`
- [[C Module]] — uses `CInput`, `parse_c`
- [[Go Module]] — uses `package_name`, `parse_go`
- [[Workspace Module]] — uses `module_path`, `parse_manifest`
- [[Error]] — uses `external`, `io`

## Used by

- [[cw-wiki]] — from `an_integration_note_says_what_is_taken_and_at_which_version`, `checks_only_the_agents_sections_of_an_explained_note`, `reports_documentation_drift_and_coverage`, `run`
- [[Repo]] — from `Repo`, `at`, `build`, `new`
- [[Generate Module]] — from `adopt_existing`, `generate`, `generate_with`
- [[Analyze Module]] — from `analyze`, `dependency_graph`
- [[Testmap Module]] — from `of`, `test_map_of`
- [[Filemap Module]] — from `build`
- [[Git Module]] — from `vault_is_behind`
- [[Service Module]] — from `reindex`

## Tested by

32 tests inline in `crates/cw-parse/src/scan.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/testmap.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-parse --lib scan::
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test testmap
```

## What the tests protect

The inline tests write fixture repositories into temporary folders and run `scan_repo` or `list_files` on them. They are the broadest tests of the parser crate, because they cross every language and the resolver.

In a test build, `scan_repo` can resolve a second time with the glob search switched to visit every glob target (`COMPARE_WITH_FULL_GLOBS`), and it asserts that both runs give the same edges and outside uses. A fixture that turns this on also proves that the glob index of the [[Resolver]] changes no answer. A normal run has no second pass.

They hold in place:

- What the walk lists: files named by `.codewikiignore`, the vault at the root, `target`, `node_modules` and similar are left out, and a nested folder called `obsidian` or a file called `target` is kept. `Unlisted::covers` never covers a path the walk lists.
- A Rust fixture with two crates gives the right crates, symbols, doc text, edges with confidence, and the outside use of `serde`.
- Scanning twice gives the same facts.
- Per language, a fixture checks that names, packages and imports link: Python, JavaScript, TypeScript, Java, Kotlin, C#, Go, and C and C++.
- Names do not match across languages, and a call edge keeps its first place.
- Workflow files are found only directly in `.github/workflows` with a `.yml` or `.yaml` ending, come back in path order, and a non-UTF-8 file gets a problem. A file over the size limit gets the same sentence in LF and CRLF form.

The `cw-wiki` tests use `scan_repo` only to feed the wiki and assert on wiki output.

Left unprotected: the size limit for a source file, non-UTF-8 source files, and the whole-scan failure on one unreadable file have no named test. `.gitignore` handling and a nested ignore file are not covered.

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
