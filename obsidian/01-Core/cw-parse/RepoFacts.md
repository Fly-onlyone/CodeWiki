---
tags: [core, cw-parse]
---

# RepoFacts

> `RepoFacts` struct defined in `cw_parse::scan`.

## What it does

`RepoFacts` is everything the scanner learned about a repository in one pass: the crates or packages, every file with its hash and size, the symbols, the edges between them, the uses of external packages, the files whose syntax had errors, and the workflow files of GitHub Actions. It is the raw material of the whole wiki. The index, the analyses, the test map and the note generators all start from one `RepoFacts`.

## Source

- `crates/cw-parse/src/scan.rs` — definition of `RepoFacts`

## How it works

`scan_repo` lists the files of the repository, then hands the list to `scan_listed`, which builds a `Scan`. It first reads what must be known about the whole repository before any file is parsed: crate manifests, JavaScript and TypeScript configuration, Python source roots, Go modules and package names, and the plan for C and C++ headers. Then each file is parsed in turn. A file bigger than the source size limit is recorded with an empty hash and no lines and is not parsed. Symbols are added once for each qualified name, and parts of one C# partial type or one Go package are merged into one symbol. After all files, the scan settles the C family, resolves the edges, and reads the workflow files in `.github/workflows` (sorted by path; a file that cannot be read gets an entry with a problem). The `RepoFacts` is returned.

The listing can be older than the reads by minutes. A listed file that is not found when the scan reads it, whether manifest, source or workflow, is left out: it has no file record, no crate and no workflow entry, so the facts describe the files that are there.

## Items

Declared as `pub struct RepoFacts`.

## Depends on

- [[Model Module]] — uses `Edge`, `FileRecord`
- [[Resolve Module]] — uses `ExternalUse`
- [[Scan Module]] — uses `WorkflowFile`
- [[Symbol]] — uses `Symbol`
- [[CrateInfo]] — uses `CrateInfo`

## Used by

- [[Scan Module]] — from `Scan`, `edge_of`, `go_edges`, `go_external_uses`
- [[Repo]] — from `Repo`, `at`, `build`, `new`
- [[Discover Module]] — from `Ctx`, `discover`, `new`
- [[Analyze Module]] — from `analyze`, `dependency_graph`
- [[Filemap Module]] — from `build`, `group_files`
- [[Generate Module]] — from `generate`, `generate_with`
- [[Testmap Module]] — from `of`, `test_map_of`
- [[Adopt Module]] — from `adopt_existing`

## Tested by

36 tests inline in `crates/cw-parse/src/scan.rs`.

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

The scan tests inside `crates/cw-parse/src/scan.rs` are split by language (C and C++, C#, Go, JavaScript and TypeScript, JVM, Python) and guard how files, symbols and edges are found. The `cw-wiki` pipeline, health and test-map tests build wikis from small repositories, so they check that the facts produce the expected notes, JavaScript and Python units, and test maps. The health tests feed the facts of a fixture crate to the dead-code, drift and file-score checks, so a wrong symbol or edge would show there as a false alarm or a missed one.

They check the effects of the facts more than the struct itself. Very large repositories and unusual layouts are not covered.

## Gotchas

- `files_with_errors` means the facts of those files may be partial, not that the scan failed.
- Workflow files are read only directly in `.github/workflows`, with a `.yml` or `.yaml` ending, not in subfolders.
- A file deleted during the scan is absent from every list, and the scan still succeeds. Any other read error fails the whole scan instead of giving partial facts.
- The struct has no `Clone`; users take what they need from it.
- Order matters: symbols and edges are resolved only after every file was parsed, so partial scans of a single file do not give the same edges.

## See also

- [[_index]]
- [[Scan Module]]
