---
tags: [core, cw-wiki]
---

# TestKind

> Where a test is written.

## What it does

Says what sort of file a test sits in. `Unit` means the tests are inside a source file, usually in a `#[cfg(test)] mod tests`. `Integration` means the tests are in a file kept apart from the code: under a `tests/` directory, or in a test project. Each `TestFile` in the test map carries one.

## Source

- `crates/cw-wiki/src/testmap.rs` — definition of `TestKind`

## How it works

The language readers in [[Testmap Module]] set the kind while they scan a file. Each language has one entry that implements `TestLanguage`: Rust, C#, Go, the JVM languages, C and C++, Python and JavaScript or TypeScript. The kind is then an input to that entry's `command`, which builds the line that runs the tests. For Rust, `Integration` gives `cargo test -p <package> --test <name>`, and only for a file directly in `tests/`. `Unit` gives a `--lib` or `--bins` run, narrowed to the module path. The JavaScript and Python readers use the kind the same way.

The kind also decides which test files the test map offers as the nearest tests of a source file. Only files of kind `Integration` are kept apart and listed; unit tests of other source files are never offered, since they belong to their own code. The kind is saved with the map, as the lowercase words `unit` and `integration`.

## Items

Declared as `pub enum TestKind`.

## Used by

- [[cw-wiki]] — from `maps_cpp_tests_and_the_command_that_runs_them`, `maps_csharp_tests_and_the_command_that_runs_them`, `maps_go_tests_and_the_command_that_runs_them`, `maps_tests_to_the_files_they_reach`
- [[Testmap Module]] — from `ImpactedTestFile`, `TestFile`, `command`
- [[Suites Module]] — from `name_notes`
- [[Csharp Module (testmap)]] — from `command`
- [[Go Module (testmap)]] — from `command`
- [[Js Module]] — from `command`
- [[CTests]] — from `command`
- [[JvmTests]] — from `command`

## Tested by

3 tests inline in `crates/cw-wiki/src/testmap.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --lib testmap::
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

The tests in `crates/cw-wiki/tests/testmap.rs` build small fixture repositories in Rust, C#, Go, the JVM languages, C++, Python and JavaScript, and check for each test file the kind it gets and the command made from it. They hold that a file under `tests/` or in a test project is `Integration`, that tests inside a source file are `Unit`, and that the command differs by kind (a `--lib` run against a `--test <name>` run). The nearest-tests test holds that only `Integration` files are offered as nearest. The inline tests of the testmap file do not look at the kind.

Left unprotected: no test pins the stored lowercase words, so a rename of a variant would change saved maps without a test failing, unless a JSON fixture happens to carry them. A language the fixtures do not use has no check of its kind.

## Gotchas

- The serialized form is lowercase. A change of variant names would change stored data.
- Only `Integration` files can be a source file's nearest tests. A test inside another source file is `Unit` and is never listed as near.

## See also

- [[_index]]
- [[Testmap Module]]
