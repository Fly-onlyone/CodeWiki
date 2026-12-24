---
tags: [core, cl-wiki]
---

# Literal

> One string literal.

## What it does

`Literal` records one string literal found in Rust source: where it opens, where it ends, and the text between the quotes. Scanners use it to look at strings without being fooled by comments or code that merely looks like text. Offsets index into the masked code of a `Scanned` value, in which comments and string contents are blanked.

## Source

- `crates/cl-wiki/src/rustscan.rs` — definition of `Literal`

## How it works

While the source is masked, each plain, byte, C or raw string is cut out. A `Literal` is stored with `open` (the opening quote), `close` (one past the closing quote and any raw-string hashes) and `value` (the text as written, escapes not decoded). The string contents in the code copy are replaced by spaces, so searching the code never matches inside a string. Callers use `Scanned::literal_at` to find the literal that opens at an offset. The contracts scan and the security scan use it to read the first argument of a call.

## Items

Declared as `pub(crate) struct Literal`.

## Used by

- [[Rustscan Module]] — from `mask`, `raw_string`, `string`
- [[Scanned]] — from `Scanned`, `literal_at`
- [[Contracts Module]] — from `first_literal`
- [[Security Module]] — from `leading_literal`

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

An inline test holds the promise of `Literal` on a sample with plain, raw, byte and character literals, comments and a nested block comment. The literals come out in order with their values as written, and a raw string keeps its inner quotes and braces. Its `open` and `close` cut the exact text from the source, including the closing hash. The line of its opening is right, and `literal_at` finds it from its opening offset. The masked code keeps the length and line count of the source, text of strings and comments is blanked, and a lifetime such as `'static` survives.

Another inline test shows that a test attribute written inside a string is no test, which is why literals are cut out first.

The contracts and security tests use literals as a side effect. The contracts test reads route paths and URLs from the first argument of a call. The security test finds a secret, a plain-HTTP URL, a SQL string and a command built with `format!`, and sees nothing in a comment. The test-map and test-file tests find test functions and test-only code with the same scan. They would fail if a literal were missed or misplaced, but they name no `Literal` rule. The health, briefing, coverage and refactor tests reach the scan only by indexing a Rust fixture.

Unprotected: an unterminated string that ends at the end of the file, C strings, and offsets after non-ASCII text have no case of their own.

## Gotchas

- `value` keeps escapes as written. A `\n` stays two characters.
- Offsets are byte offsets in the source. They stay valid in the masked code because only ASCII bytes are overwritten.
- An unterminated string ends at the end of the file, and its `close` is clamped to the source length.
- Only strings are literals. A character literal such as `'c'` is blanked in the masked code but is not recorded, and a lifetime is left as it is.
- Plain, byte (`b""`), C (`c""`) and raw (`r""`, `br""`, `cr""`) strings are all cut out. For a raw string, `close` lies past the closing quote and its hashes.
- Literals come in source order, so `literal_at` finds one by binary search on its opening offset.

## See also

- [[_index]]
- [[Rustscan Module]]
