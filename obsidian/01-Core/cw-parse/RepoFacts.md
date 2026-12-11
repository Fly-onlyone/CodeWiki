---
tags: [core, cw-parse]
---

# RepoFacts

> `RepoFacts` struct defined in `cw_parse::scan`.

## Source

- `crates/cw-parse/src/scan.rs` — definition of `RepoFacts`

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

33 tests inline in `crates/cw-parse/src/scan.rs`.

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
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test testmap
```

## See also

- [[_index]]
- [[Scan Module]]
