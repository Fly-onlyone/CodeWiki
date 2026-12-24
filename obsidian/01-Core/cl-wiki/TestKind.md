---
tags: [core, cl-wiki]
---

# TestKind

> Where a test is written.

## What it does

Says what sort of file a test sits in. `Unit` means the tests belong to a source file: they are inside it, usually in a `#[cfg(test)] mod tests`, or they stand in a file kept next to it for that purpose, such as `src/net/tests.rs`. `Integration` means the tests are in a file kept apart from the code: under a `tests/` directory, or in a test project. Each `TestFile` in the test map carries one.

## Source

- `crates/cl-wiki/src/testmap.rs` — definition of `TestKind`

## How it works

The language readers in [[Testmap Module]] set the kind while they scan a file. Each language has one entry that implements `TestLanguage`: Rust, C#, Go, the JVM languages, C and C++, Python and JavaScript or TypeScript. A file in a test folder is `Integration`, unless it is a Rust unit-test file (see [[Rustscan Module]]): those are test code, yet still `Unit`, and `credits_of` credits each to the module file it tests (`src/net.rs` for `src/net/tests.rs`).

The kind is then an input to that entry's `command`, which builds the line that runs the tests. For Rust, `Integration` gives `cargo test -p <package> --test <name>`, and only for a file directly in `tests/`, or in a folder there that is a target's module. `Unit` gives a `--lib` or `--bins` run, narrowed to the module path. The JavaScript and Python readers use the kind the same way.

The kind also decides which test files count as the nearest tests of a source file. `map_of` keeps two nearest lists. Files of kind `Integration` feed the first. Unit-test files kept apart from a module feed a second one, and only for source files other than the module they test. `TestMap::nearest` uses the second list only when the first has nothing within reach. Tests written inside a source file are never offered, since they belong to their own code. The kind is saved with the map, as the lowercase words `unit` and `integration`.

## Items

Declared as `pub enum TestKind`.

## Used by

- [[Testmap Module]] — from `ImpactedTestFile`, `TestFile`, `command`
- [[Suites Module]] — from `name_notes`
- [[Csharp Module (testmap)]] — from `command`
- [[Go Module (testmap)]] — from `command`
- [[Js Module]] — from `command`
- [[CTests]] — from `command`
- [[JvmTests]] — from `command`
- [[PythonTests]] — from `command`

## Tested by

8 tests in `crates/cl-wiki/src/testmap/tests.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --lib testmap::tests::
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The tests in `crates/cl-wiki/tests/testmap.rs` and its language files build small fixture repositories in Rust, C#, Go, the JVM languages, C++, Python and JavaScript, and check the kind of test files and the commands made from them. They hold that a file under `tests/` or in a test project is `Integration`, that tests inside a source file are `Unit`, and that the Rust command differs by kind (a `--lib` run against a `--test <name>` run). The Python tests in `crates/cl-wiki/tests/testmap/js_py.rs` hold that a file in `tests` is `Integration`.

The nearest-test tests hold that `Integration` files come first, that the tests inside another source file are never listed, and that a unit-test file kept apart from another module is listed only when no `Integration` file is near enough.

The test-file tests in `crates/cl-wiki/tests/test_files.rs` hold that unit tests kept apart from their module stay `Unit`, are credited to that module and run with it. The unit tests in `crates/cl-wiki/src/testmap/tests.rs` check the Rust command for both kinds, including unit-test files.

Left unprotected: no test pins the stored lowercase words, so a rename of a variant would change saved maps without a test failing. A language the fixtures do not use has no check of its kind.

## Gotchas

- The serialized form is lowercase. A change of variant names would change stored data.
- `Integration` files are a source file's nearest tests. A unit-test file kept apart (`src/tests.rs`) is listed for another source file only when no `Integration` file is near.
- A test written inside a source file is `Unit` and is never listed as near another file.
- A unit-test file kept apart is `Unit` although it is test code. It is credited to its module only when that module's file exists.

## See also

- [[_index]]
- [[Testmap Module]]
