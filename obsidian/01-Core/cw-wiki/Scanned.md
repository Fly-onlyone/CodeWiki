---
tags: [core, cw-wiki]
---

# Scanned

> `Scanned` struct defined in `cw_wiki::rustscan` with 7 methods.

## What it does

The result of scanning one Rust file with [[Rustscan Module]]. It holds a masked copy of the source where comments and string contents are spaces, the string literals, the test functions, and the byte ranges that exist only in test builds. The security rules, the contract finder and the test map use it to search code safely and to ignore test code.

## Source

- `crates/cw-wiki/src/rustscan.rs` — definition of `Scanned`

## How it works

`new` masks the source, builds a table of line starts, and finds tests. Queries then work on byte offsets of the masked code. `find` returns offsets where a word occurs as a whole identifier or path, so `env` does not match `environment`. Words that start or end with a symbol are cut only on the identifier side. `matching` and `statement_end` walk brackets to find where a block or statement ends. `line_of` is a binary search over line starts. `in_test` checks whether an offset lies inside a test region. `literal_at` finds a literal by its opening quote.

## Items

Declared as `pub(crate) struct Scanned`.

Members:

- `pub fn new(source: &str) -> Self` — public method, returns `Self`; called by `scan_source`.
- `pub fn line_of(&self, offset: usize) -> u32` — 1-based line of a byte offset.
- `pub fn in_test(&self, offset: usize) -> bool` — true when `offset` lies in an item compiled only for tests.
- `pub fn literal_at(&self, open: usize) -> Option<&Literal>` — the literal whose opening quote is at `open`.
- `pub fn find<'a>(&'a self, word: &'a str) -> impl Iterator<Item = usize> + 'a` — offsets where `word` occurs in code as a whole identifier or path.
- `pub fn matching(&self, open: usize) -> usize` — offset one past the bracket closing the one at `open`.
- `pub fn statement_end(&self, from: usize) -> usize` — end of the statement containing `from`: the next `;` outside nested brackets, or the end of the enclosing block.

## Depends on

- [[Rustscan Module]] — uses `find_tests`, `is_ident`, `mask`, `matching`
- [[Literal]] — uses `Literal`
- [[TestFn]] — uses `TestFn`

## Used by

- [[Security Module]] — from `bound_to_format`, `call_args`, `command_injection`, `defines_command`
- [[Contracts Module]] — from `attribute_routes`, `call_open`, `first_literal`, `fn_body`
- [[Testmap Module]] — from `tests`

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

The inline tests pin the promises the other modules lean on. Masking keeps every byte offset and line count of the source, so an offset found in the masked code is valid in the original. Comments (also nested ones), string contents, raw strings and byte strings are blanked, but lifetimes such as `'static` survive, and each literal is still recorded with its value and its opening and closing offsets. Test discovery finds `#[test]` and `#[tokio::test]` functions with their lines, treats `#[cfg(test)]` and `#[cfg(all(test, ...))]` items as test-only regions, and does not treat `#[cfg(not(test))]` as one. A `#[test]` that only appears inside a string is ignored. `find` matches whole identifiers only, and `statement_end` stops at the right `;`.

The integration tests of the security scan, the contract finder and the test map (`crates/cw-wiki/tests/testmap.rs`) use `Scanned` indirectly: they show that its answers feed real findings and that test code is skipped. The health, coverage, refactor and briefing tests reach it only when they index or generate Rust fixtures. The briefing tests check session briefing text and waiting counts, and the health tests check dead code, drift and file scores; neither asserts anything `Scanned` decides. None tests `Scanned` on its own.

Left unprotected: `matching` on unbalanced input, `literal_at` with an offset that is not a quote, `find` for a word that begins or ends with a symbol, and odd Rust syntax such as macros that generate quotes. A change there would not fail a test directly.

## Gotchas

- All offsets are byte offsets into the masked code, and they equal offsets into the original source.
- `find` never matches inside comments or strings, because they are blanked. Look in `literals` for string contents.
- `statement_end` stops at the first unbalanced closing bracket, so it also ends at the end of the enclosing block.
- Fields `line_starts` and `test_regions` are private. Use `line_of` and `in_test`.

## See also

- [[_index]]
- [[Rustscan Module]]
