---
tags: [core, cl-wiki, module]
---

# Go Module (testmap)

> Go tests: the test, fuzz, example and benchmark functions of the `_test.go` files, run by `go test` on their package from the module's folder.

## What it does

This is the Go entry of the test map. It finds Go test functions in `_test.go` files, writes the `go test` command that runs them, and merges the commands of several files into one run per package. It also makes a change to any non-test file of a Go package reach the package's tests, because Go tests do not import the code they test. That rule is a group, not a set of edges, so a package of thousands of files stays cheap.

## Source

- `crates/cl-wiki/src/testmap/go.rs` — module `cl_wiki::testmap::go`

## How it works

`go_test_kind` applies the rules of `go test`: the name starts with `Test`, `Benchmark`, `Fuzz` or `Example`, the next letter is not lower case, and the parameter is `testing.T`, `B` or `F` (none for an example). `GoTests::command` finds the module folder (the longest Go module path above the file) and the package path (`./internal/store` or `.`). It writes `go test [-C module] package -run '^(A|B)$'`. Benchmarks go to `-bench`. A file of only benchmarks gets `-run '^$'` so that no test runs.

`commands` takes each command apart with `split_go_command`, groups by the base command, and unions the names. Past `MAX_GO_NAMES` run names the `-run` filter is dropped, so the package runs whole.

`go_package_groups` collects, for each folder that holds both `_test.go` files and other Go files, one `Groups` entry: the non-test files of the folder are its members, the test files are what they reach. It covers both `package x` and `package x_test`. A search over the dependency graph takes the group's step once, however many of its files it meets, so the cost is files plus tests, not files times tests. Written as edges, a package of thousands of files would make files-times-tests paths in the index, so the rule is kept out of the edges and the index.

## Items

- `const MAX_GO_NAMES: usize` — more tests than this in one package, and the package runs whole: a list of names would be longer than the run it saves.
- `pub(super) struct GoTests` — internal struct; used by `LANGUAGES`.
- `enum GoTest` — what kind of test a Go function is, by the rules of `go test`: the name starts with `Test`, `Benchmark`, `Fuzz` or `Example` and what follows does not start with a lower-case letter, and the parameter says which: a `*testing.T`, `*testing.B` or `*testing.F`, none for an example.
- `fn split_go_command(command: &str) -> (String, Vec<String>, Vec<String>)` — the parts of a command `GoTests::command` wrote: what runs the package, the names `-run` selects and the names `-bench` selects.
- `pub(super) fn go_package_groups(files: &[String]) -> Groups` — A Go test file builds with every file of its package, without importing it: the tests of `package store` and of `package store_test` in one folder both run for a change to any non-test file of that folder. The non-test files of each folder that has `_test.go` files are one group, which reaches those test files in one step. The rule stays out of the dependency edges and out of the index: as edges, a package of thousands of files would give each of its files every test file of it, files times tests paths.

And 1 more private item with no comment.

## Depends on

- [[Testmap Module]] — uses `Env`, `Groups`, `ImpactedTestFile`, `TestCase`
- [[Detect Module]] — uses `is_test_file`
- [[Language]] — uses `Language`
- [[Symbol]] — uses `Symbol`
- [[TestKind]] — uses `TestKind`

## Used by

- [[Testmap Module]] — from `LANGUAGES`, `gather`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The Go tests of the map use a fixture with a package that has an in-package and an external test file, a package that imports it, a package with many tests, a package with none, and a second module in a folder of its own. They hold the rules of what counts as a test: tests, benchmarks, fuzz targets and examples count, while `TestMain`, a lower-case helper and `Testimony` do not. They hold the commands: `-run` and `-bench` filters, `-C` for a module below the root, and `-run '^$'` for a file of benchmarks alone. Several files of one package fold into one run, and past the limit of names the package runs whole.

They also hold that every non-test file of a package reaches the package's test files directly, that a package that imports another is reached one step farther, and that code no test reaches is untested. A shared test checks that the map from a scan equals the map from the index, on the Go fixture too.

The tests about unit tests in files of their own use Rust fixtures only, so they say nothing of Go.

Unprotected: `split_go_command` on unusual flag layouts, packages with build tags, and the cost of the group rule for a very large package.

## Gotchas

- Go tests do not import the code, so the package group is the only link from code to test. It lives in the map and in `impacted_tests`, not in the index edges.
- `split_go_command` reads text that `command` wrote. Changing the flag layout in one breaks the other.
- Examples are run through `-run`, not `-bench`.
- A folder with only test files, or only non-test files, makes no group.

## See also

- [[_index]]
- [[cl-wiki]]
