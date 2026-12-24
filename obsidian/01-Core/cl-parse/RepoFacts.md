---
tags: [core, cl-parse]
---

# RepoFacts

> `RepoFacts` struct defined in `cl_parse::scan`.

## What it does

`RepoFacts` is everything the scanner learned about a repository in one pass: the crates or packages, every file with its hash and size, the symbols, the edges between them, the uses of external packages, the files whose syntax had errors, and the workflow files of GitHub Actions. It is the raw material of the whole wiki. The index, the analyses, the test map and the note generators all start from one `RepoFacts`.

## Source

- `crates/cl-parse/src/scan.rs` — definition of `RepoFacts`

## How it works

`scan_repo` lists the files with `list_files`, then hands the list to `scan_listed`, which builds a `Scan`. The listing honors `.gitignore` and `.codeloreignore`. The legacy `.codewikiignore` is read too, and where both name a path the new one wins. The vault folder, `.git`, `target`, `node_modules`, a vendored Go tree and a second checkout of the same code (a linked git worktree inside the repository) are never listed.

The scan first reads what the whole repository says before any file is parsed: crate manifests, JavaScript and TypeScript configuration, Python source roots, Go modules and package names, and the plan for C and C++ headers. Then each file is parsed in turn. A file bigger than the source size limit is recorded with an empty hash and is not parsed. Symbols are added once for each qualified name, and parts of one C# partial type or one Go package are merged. After all files, the scan settles the C family, resolves the edges, and reads the workflow files in `.github/workflows` (sorted by path; an unreadable file gets an entry with a problem).

`scan_listed` logs one Info line at the end: the number of files, the total, and the milliseconds spent on the build files, parsing, linking imports and resolving names.

The listing can be older than the reads by minutes. A listed file that is gone when the scan reads it, whether manifest, source or workflow, is left out: it has no file record, crate or workflow entry. `is_gone` decides this: the file is not found, or the path is a folder now. Windows answers a read of a folder with "access is denied", and the scan treats that like a deleted file. It logs each file it leaves out.

## Items

Declared as `pub struct RepoFacts`.

## Depends on

- [[Model Module]] — uses `Edge`, `FileRecord`
- [[Resolve Module]] — uses `ExternalUse`
- [[Scan Module]] — uses `WorkflowFile`
- [[Symbol]] — uses `Symbol`
- [[CrateInfo]] — uses `CrateInfo`

## Used by

- [[Scan Module]] — from `Scan`, `read`, `scan_listed`, `scan_repo`
- [[Repo]] — from `Repo`, `at`, `build`, `new`
- [[Discover Module]] — from `Ctx`, `discover`, `new`
- [[Analyze Module]] — from `analyze`, `dependency_graph`
- [[Filemap Module]] — from `build`, `group_files`
- [[Generate Module]] — from `generate`, `generate_with`
- [[Testmap Module]] — from `of`, `test_map_of`
- [[Adopt Module]] — from `adopt_existing`

## Tested by

40 tests in `crates/cl-parse/src/scan/tests/c_cpp.rs`, `crates/cl-parse/src/scan/tests/csharp.rs`, `crates/cl-parse/src/scan/tests/go.rs`, `crates/cl-parse/src/scan/tests/js_ts.rs`, `crates/cl-parse/src/scan/tests/jvm.rs`, `crates/cl-parse/src/scan/tests/mod.rs`, `crates/cl-parse/src/scan/tests/python.rs`, and `crates/cl-parse/src/scan/tests/removed.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`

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

The scan tests under `crates/cl-parse/src/scan/` are split by language (C and C++, C#, Go, JavaScript and TypeScript, JVM, Python) and guard how files, symbols and edges are found. The tests in `crates/cl-parse/src/scan/tests/removed.rs` guard a listing that is older than the files. A listed manifest, source file or workflow that was deleted, or that a folder replaced, is left out of the files, crates and workflows, and no other record names it: the tests search the whole debug text of the facts for the missing names, so an edge to the module of a removed import would fail. On Windows a file held open by another program still fails the scan, so its notes are not retired by mistake. That test runs on Windows only.

The `cl-wiki` pipeline, health and test map tests build wikis from small repositories, so they check that the facts produce the expected notes, JavaScript and Python units, and test maps. One link test reads the facts directly: a call matched only by an equal method name stays in the edges with low confidence, while the notes do not show it as a use. One test map test in `crates/cl-wiki/tests/testmap/js_py.rs` scans each fixture and checks that the test map made from those facts is the one made from the index. The health tests feed the facts of a fixture crate to the dead-code, drift and file-score checks, so a wrong symbol or edge would show there as a false alarm or a missed one.

They check the effects of the facts more than the struct itself. Very large repositories are not covered.

## Gotchas

- `files_with_errors` means the facts of those files may be partial, not that the scan failed.
- Workflow files are read only directly in `.github/workflows`, with a `.yml` or `.yaml` ending, not in subfolders.
- A file deleted during the scan, or replaced by a folder, is absent from every list, and the scan still succeeds. Any other read error, such as a file another program holds open, fails the whole scan instead of giving partial facts. That is deliberate: a file locked for a moment must not make its notes retire.
- The struct has no `Clone`; users take what they need from it.
- Order matters: symbols and edges are resolved only after every file was parsed, so partial scans of a single file do not give the same edges.

## See also

- [[_index]]
- [[Scan Module]]
