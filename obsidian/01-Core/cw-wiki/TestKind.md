---
tags: [core, cw-wiki]
---

# TestKind

> Where a test is written.

## What it does

Says what sort of file a test sits in. `Unit` means the tests belong to a source file: they are inside it, usually in a `#[cfg(test)] mod tests`, or they stand in a file kept next to it for that purpose, such as `src/net/tests.rs`. `Integration` means the tests are in a file kept apart from the code: under a `tests/` directory, or in a test project. Each `TestFile` in the test map carries one.

## Source

- `crates/cw-wiki/src/testmap.rs` — definition of `TestKind`

## How it works

The language readers in [[Testmap Module]] set the kind while they scan a file. Each language has one entry that implements `TestLanguage`: Rust, C#, Go, the JVM languages, C and C++, Python and JavaScript or TypeScript. A file in a test folder is `Integration`, unless it is a Rust unit-test file (see [[Rustscan Module]]): those are test code, yet still `Unit`, and `credits_of` credits each to the module file it tests (`src/net.rs` for `src/net/tests.rs`).

The kind is then an input to that entry's `command`, which builds the line that runs the tests. For Rust, `Integration` gives `cargo test -p <package> --test <name>`, and only for a file directly in `tests/`, or in a folder there that is a target's module. `Unit` gives a `--lib` or `--bins` run, narrowed to the module path. The JavaScript and Python readers use the kind the same way.

The kind also decides which test files count as the nearest tests of a source file. While `map_of` searches, only files of kind `Integration` feed the nearest list, which it keeps as places in `test_files` with a step count; unit tests of other source files are never offered, since they belong to their own code. The one exception is a unit-test file kept apart from a module: `nearest` adds it to the runs of the module it tests. The kind is saved with the map, as the lowercase words `unit` and `integration`.

## Items

Declared as `pub enum TestKind`.

## Used by

- [[cw-wiki]] — from `maps_cpp_tests_and_the_command_that_runs_them`, `maps_csharp_tests_and_the_command_that_runs_them`, `maps_go_tests_and_the_command_that_runs_them`, `maps_tests_to_the_files_they_reach`
- [[Testmap Module]] — from `ImpactedTestFile`, `TestFile`, `command`
- [[Suites Module]] — from `name_notes`, `test_file`
- [[Csharp Module (testmap)]] — from `command`
- [[Go Module (testmap)]] — from `command`
- [[Js Module]] — from `command`
- [[CTests]] — from `command`
- [[JvmTests]] — from `command`

## Tested by

8 tests inline in `crates/cw-wiki/src/testmap.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --lib testmap::tests::
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

The tests in `crates/cw-wiki/tests/testmap.rs` and its language files build small fixture repositories in Rust, C#, Go, the JVM languages, C++, Python and JavaScript, and check for each test file the kind it gets and the command made from it. They hold that a file under `tests/` or in a test project is `Integration`, that tests inside a source file are `Unit`, and that the command differs by kind (a `--lib` run against a `--test <name>` run). The nearest-tests test holds that only `Integration` files are offered as nearest. The test-file tests hold that unit tests kept apart from their module stay `Unit`, are credited to that module and run with it. The unit tests in `crates/cw-wiki/src/testmap/tests.rs` check the Rust command for both kinds, including unit-test files.

Left unprotected: no test pins the stored lowercase words, so a rename of a variant would change saved maps without a test failing, unless a JSON fixture happens to carry them. A language the fixtures do not use has no check of its kind.

## Gotchas

- The serialized form is lowercase. A change of variant names would change stored data.
- Only `Integration` files can be a source file's nearest tests. A test inside another source file is `Unit` and is never listed as near.
- A unit-test file kept apart (`tests.rs`, or a file under `src/**/tests/`) is `Unit` although it is test code. It has no nearest-test listing of its own, and it is credited to its module only when that module's file exists.

## See also

- [[_index]]
- [[Testmap Module]]
