---
tags: [core, cw-wiki, module]
---

# Go Module (testmap)

> Go tests: the test, fuzz, example and benchmark functions of the `_test.go` files, run by `go test` on their package from the module's folder.

## Source

- `crates/cw-wiki/src/testmap/go.rs` — module `cw_wiki::testmap::go`

## How it works

1. `gather` in [[Testmap Module]] calls `add_go_package_dependents`. `add_go_package_dependents` calls `is_test_file` in [[Detect Module]].

## Items

- `const MAX_GO_NAMES: usize` — more tests than this in one package, and the package runs whole: a list of names would be longer than the run it saves.
- `pub(super) struct GoTests` — internal struct; used by `LANGUAGES`.
- `enum GoTest` — what kind of test a Go function is, by the rules of `go test`: the name starts with `Test`, `Benchmark`, `Fuzz` or `Example` and what follows does not start with a lower-case letter, and the parameter says which: a `*testing.T`, `*testing.B` or `*testing.F`, none for an example.
- `fn split_go_command(command: &str) -> (String, Vec<String>, Vec<String>)` — the parts of a command `GoTests::command` wrote: what runs the package, the names `-run` selects and the names `-bench` selects.
- `add_go_package_dependents` — A Go test file builds with every file of its package, without importing it: the tests of `package store` and of `package store_test` in one folder both run for a change to any non-test file of that folder. Each such file gets those test files as dependents. The edges stay out of the index, where a package of hundreds of files would make tens of thousands of them.

And 1 more private item with no comment.

## Depends on

- [[Testmap Module]] — uses `Env`, `ImpactedTestFile`, `TestCase`, `TestLanguage`
- [[Detect Module]] — uses `is_test_file`
- [[Language]] — uses `Language`
- [[Symbol]] — uses `Symbol`
- [[TestKind]] — uses `TestKind`

## Used by

- [[Testmap Module]] — from `LANGUAGES`, `gather`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## See also

- [[_index]]
- [[cw-wiki]]
