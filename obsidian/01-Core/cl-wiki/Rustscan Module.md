---
tags: [core, cl-wiki, module]
---

# Rustscan Module

> A light lexical scan of Rust source, shared by the test map and the security rules.

## What it does

A small scanner for Rust source, not a parser. The main parser skips unit-test modules on purpose. The test map and the security rules still need to know three things: which bytes are real code, which are string literals, and which belong to test-only items. This module answers them. It produces a [[Scanned]] value in which comments and the insides of literals are replaced by spaces, so a pattern search can never match inside a comment or a string.

## Source

- `crates/cl-wiki/src/rustscan.rs` — module `cl_wiki::rustscan`

## How it works

`mask` walks the source byte by byte. It blanks line comments and nested block comments. It reads normal strings (`string`), raw strings with any number of hashes (`raw_string`), byte and C strings, and character literals (`char_or_lifetime`, which also steps over lifetimes). Blanking keeps newlines and byte offsets, so a position in the masked code is a position in the source. Each string is saved as a [[Literal]] with its open and close offsets.

`find_tests` then scans the masked code for attributes. `classify` sorts them: a test attribute (`test`, `tokio::test`, `rstest`, `test_case`), a `cfg(test)` attribute, or other. For a hit it skips further attributes, walks the item header to its body or semicolon using `matching` for brackets, and records the byte range as a test region. For test attributes it also finds the function name with `fn_name` and saves a [[TestFn]]. An inner attribute `#![cfg(test)]` marks the rest of the file.

The module also holds helpers about paths, which need no scan. `is_test_path` says whether a path is test code: a `tests`, `benches` or `examples` folder, or a unit-test file. `is_unit_test_file` finds Rust unit tests kept apart from their module (`src/net/tests.rs`, or any file under `src/net/tests/`), using `tested_module_dir`. `unit_test_parent` names the file of the module such a file tests, given a function that says which files exist: `net.rs`, else `net/mod.rs`. For `src/tests.rs` it is the crate root: first the library file a manifest names (collected by `lib_roots`), then `lib.rs`, then `main.rs`. `build_script` gives the path of a crate's `build.rs`.

## Items

- [[Literal]] — one string literal.
- [[TestFn]] — A `#[test]`-like function found in a file.
- [[Scanned]] — struct
- `pub(crate) fn is_test_path(path: &str) -> bool` — true for paths under a `tests`, `benches` or `examples` directory, and for a Rust unit-test file (`is_unit_test_file`).
- `pub(crate) fn is_unit_test_file(path: &str) -> bool` — true for a Rust file of unit tests kept apart from the module they test: `src/**/tests.rs`, or any `.rs` file under a `src/**/tests/` folder.
- `fn tested_module_dir(path: &str) -> Option<&str>` — the folder of the module whose unit tests `path` holds: `src/net` for `src/net/tests.rs` and for `src/net/tests/proxy.rs`.
- `unit_test_parent` — the file of the module a unit-test file (`is_unit_test_file`) tests: `net.rs` for `net/tests.rs` or `net/tests/proxy.rs`, else `net/mod.rs`, and the crate root for `src/tests.rs`: the one `lib_roots` has for the folder (`LibRoots`), `lib.rs` or `main.rs`. `exists` says which files there are; `None` when none of them is.
- `pub(crate) type LibRoots = std::collections::HashMap<String, String>` — the root files of the libraries whose manifest names one, by the folder they stand in: `crates/tray/src` -> `crates/tray/src/tray.rs`.
- `pub(crate) fn lib_roots(crates: &[cl_parse::CrateInfo]) -> LibRoots` — the `LibRoots` of `crates`.
- `pub(crate) fn build_script(dir: &str) -> String` — the path of the build script of a crate in `dir` (`""` for the repository root).
- `fn mask(source: &str) -> (String, Vec<Literal>)` — blank comments and literal contents; collect string literals.
- `fn string(source: &str, code: &mut [u8], literals: &mut Vec<Literal>, open: usize) -> usize` — consume a `"…"` literal whose opening quote is at `open`.
- `raw_string` — consume a raw string whose opening quote is at `open`, closed by a quote and `hashes` hash signs.
- `fn char_or_lifetime(source: &str, code: &mut [u8], open: usize) -> usize` — blank a character literal starting at `open`, or step over a lifetime.
- `fn matching(code: &[u8], open: usize) -> usize` — offset one past the bracket that closes the one at `open`.
- `enum Attr` — what an attribute says about the item it is on.
- `fn find_tests(code: &str, line_of: impl Fn(usize) -> u32) -> (Vec<TestFn>, Vec<(usize, usize)>)` — find test functions and test-only byte ranges in masked code.
- `fn fn_name(code: &str, from: usize, to: usize) -> Option<(String, usize)>` — name and offset of the function declared in `code[from..to]`.

And 3 more private items with no comment.

## Depends on

- [[CrateInfo]] — uses `CrateInfo`, `lib_root`
- [[Literal]] — uses `Literal`
- [[TestFn]] — uses `TestFn`

## Used by

- [[Testmap Module]] — from `Facts`, `TestMap`, `apart_of`, `credited_source`
- [[Refactor Module]] — from `break_cycles`, `extract_types`, `move_functions`, `split_files`
- [[Scanned]] — from `find`, `matching`, `new`, `statement_end`
- [[Contracts Module]] — from `scan`, `scan_source`
- [[Health Module]] — from `dead_code`, `is_test_symbol`
- [[Security Module]] — from `scan`, `scan_source`
- [[Coverage Module]] — from `report`
- [[Test Notes Module]] — from `tested`

## Tested by

5 tests inline in `crates/cl-wiki/src/rustscan.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/refactor.rs`, `crates/cl-wiki/tests/security.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`
- and 5 more

```sh
cargo test -p cl-wiki --lib rustscan::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test contracts
cargo test -p cl-wiki --test coverage
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test refactor
cargo test -p cl-wiki --test security
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The inline tests hold the promises of the scanner:

- comments and the insides of literals are blanked while the length, the line count and every offset stay the same; nested block comments, raw strings with hashes, byte strings and character literals are handled, and a lifetime survives;
- test functions and test-only regions are found: `#[test]`, an async test with an extra attribute, items under `cfg(test)` and `cfg(all(test, ...))`; code under `cfg(not(test))` and an ordinary function are not in a test;
- a test attribute written inside a string is no test;
- whole words and statement ends are found, so `unsafe_thing` is not a hit for `unsafe`;
- unit-test files are test paths and credit the module they test, a named library file before `main.rs`, while look-alikes such as `contests.rs` or a `src` folder inside `tests` are not; the build script path is right for the root and a crate folder.

The test-map tests (`crates/cl-wiki/tests/testmap.rs`) pin the found test names and lines from fixture crates. `crates/cl-wiki/tests/test_files.rs` holds that unit tests in files of their own credit their module and run with it, and that they and a build script are no dead code. The security and contracts tests show that a comment or a test router is never read as code.

The health, coverage, refactor and briefing tests reach the scanner only when they index or generate a Rust fixture, so a failure there is not a failure of this module.

Unprotected: an unclosed bracket in `matching`, the inner attribute `#![cfg(test)]` that marks the rest of a file, and the attributes `rstest` and `test_case`. The scan is lexical, so macros that generate tests are outside what any test claims.

## Gotchas

- `cfg(not(test))` is not counted as a test region.
- After a hit the scan steps past the attribute only, not the item, so tests nested in a test module are found too. Duplicate name and line pairs are skipped.
- Literal values keep escapes as written, and the masked code only blanks ASCII bytes, so non-ASCII text stays valid.
- `is_test_path` here matches `tests`, `benches` and `examples` folders and unit-test files (`tests.rs`, or files under `src/**/tests/`). A `src` folder inside a `tests`, `benches` or `examples` folder is no crate's, so its `tests.rs` is not a unit-test file. The planner has its own version that also matches `test` and works on module paths.
- `unit_test_parent` returns `None` when the module file does not exist, so a caller must handle a unit-test file with no parent.
- An unclosed bracket makes `matching` return the end of the file.

## See also

- [[_index]]
- [[cl-wiki]]
