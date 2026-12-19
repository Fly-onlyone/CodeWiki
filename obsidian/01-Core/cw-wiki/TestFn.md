---
tags: [core, cw-wiki]
---

# TestFn

> A `#[test]`-like function found in a file.

## What it does

A record of one test function found in a Rust file: its name and the line where it is declared. The test map uses these records to link tests to the code they cover.

## Source

- `crates/cw-wiki/src/rustscan.rs` — definition of `TestFn`

## How it works

`find_tests` in [[Rustscan Module]] creates one for each function marked with a test attribute such as `test`, `tokio::test`, `rstest` or `test_case`. [[Scanned]] keeps them in a list called `tests`, in source order.

## Items

Declared as `pub(crate) struct TestFn`.

## Used by

- [[Rustscan Module]] — from `find_tests`
- [[Scanned]] — from `Scanned`

## Tested by

5 tests inline in `crates/cw-wiki/src/rustscan.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/contracts.rs`, `crates/cw-wiki/tests/coverage.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/refactor.rs`, `crates/cw-wiki/tests/security.rs`, `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`
- and 5 more

```sh
cargo test -p cw-wiki --lib rustscan::
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test contracts
cargo test -p cw-wiki --test coverage
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test refactor
cargo test -p cw-wiki --test security
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

`TestFn` has no logic, so no test checks the struct itself. The inline tests of `crates/cw-wiki/src/rustscan.rs` check the records it holds: a `#[test]` and a `#[tokio::test]` function are found with the right names and lines (`adds` on line 8, `waits` on line 12, the line of `fn`, not of the attribute), in source order, an `#[ignore]` attribute between them does not hide one, helpers inside the test module are no records, and a `#[test]` written inside a string literal produces no record.

The test-map tests in `crates/cw-wiki/tests/testmap.rs` check the same records through a fixture workspace. They expect the names of the tests of each file (`squares`, `square_area` and `zero_side`, and `runs` under `#[tokio::test]`), the line of one test, and the total of four tests. The briefing, contracts, coverage, health, refactor, security and test-file tests only build a fixture and scan it; they never assert on a `TestFn`.

Left unprotected: the `rstest` and `test_case` attributes, and the rule that a function with the same name and line is stored once. No test names them.

## Gotchas

- The line is that of the `fn` keyword, not of the attribute.
- A function with the same name on the same line is stored once.
- Only functions with a test attribute are listed. A helper inside a test module is not a `TestFn`, though it lies in a test region.

## See also

- [[_index]]
- [[Rustscan Module]]
