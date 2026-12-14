---
tags: [core, cw-wiki, module]
---

# Go Module (testmap)

> Go tests: the test, fuzz, example and benchmark functions of the `_test.go` files, run by `go test` on their package from the module's folder.

## What it does

This is the Go entry of the test map. It finds Go test functions in `_test.go` files, writes the `go test` command that runs them, and merges the commands of several files into one run per package. It also makes a change to any non-test file of a Go package reach the package's tests, because Go tests do not import the code they test.

## Source

- `crates/cw-wiki/src/testmap/go.rs` — module `cw_wiki::testmap::go`

## How it works

`go_test_kind` applies the rules of `go test`: the name starts with `Test`, `Benchmark`, `Fuzz` or `Example`, the next letter is not lower case, and the parameter is `testing.T`, `B` or `F` (none for an example). `GoTests::command` finds the module folder (the longest Go module path above the file) and the package path (`./internal/store` or `.`). It writes `go test [-C module] package -run '^(A|B)$'`. Benchmarks go to `-bench`. A file of only benchmarks gets `-run '^$'` so that no test runs.

`commands` takes each command apart with `split_go_command`, groups by the base command, and unions the names. Past `MAX_GO_NAMES` run names the `-run` filter is dropped, so the package runs whole.

`add_go_package_dependents` puts the test files of a folder in the dependents of every non-test Go file of the same folder, covering both `package x` and `package x_test`. These edges are kept out of the index, because a package of hundreds of files would make tens of thousands of them.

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

## What the tests protect

The Go testmap tests check that Go tests are mapped with the command that runs them and that a change lists the Go tests it can break. They do not target the benchmark-only case, the `-C` flag for a nested module, or the more-than-eight fallback, as far as I could find.

## Gotchas

- Go tests do not import the code, so the package-level dependents are the only link from code to test.
- `split_go_command` reads text that `command` wrote. Changing the flag layout in one breaks the other.
- Examples are run through `-run`, not `-bench`.

## See also

- [[_index]]
- [[cw-wiki]]
