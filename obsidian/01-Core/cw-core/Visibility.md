---
tags: [core, cw-core]
---

# Visibility

> Who can reach a symbol.

## What it does

`Visibility` says who can see a symbol: `Public`, `Crate` or `Private`. Every `Symbol` carries one. The language parsers set it from each language's own rules (for example `pub`, `internal`, or a leading underscore). The store keeps it as text, and tools such as dead-code search use it to judge how widely a symbol can be reached.

## Source

- `crates/cw-core/src/model.rs` — definition of `Visibility`

## How it works

`as_str` turns the value into the text `public`, `crate` or `private`. The store writes that text into its table. `parse` does the reverse when `symbol_from_row` reads a row back; any other text gives `Private`. The language modules in `cw-parse` build the enum directly in their own `visibility` helpers.

## Items

Declared as `pub enum Visibility`.

Members:

- `pub fn as_str(self) -> &'static str` — the lowercase name of the visibility, as it is stored. `Visibility::parse` reads it back.
- `pub fn parse(s: &str) -> Self` — the visibility of a name written by `Visibility::as_str`; any other text gives `Private`.

## Used by

- [[Csharp Module]] — from `Ctx`, `visibility`
- [[Typescript Module]] — from `member_visibility`, `visibility`
- [[Store Module]] — from `symbol_from_row`
- [[C Module]] — from `visibility`
- [[Go Module]] — from `visibility`
- [[Java Module]] — from `visibility`
- [[Kotlin Module]] — from `visibility`
- [[Python Module]] — from `visibility`

## Tested by

3 tests inline in `crates/cw-core/src/model.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline/explained.rs`

```sh
cargo test -p cw-core --lib model::
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

I found no test that checks `Visibility` itself. The unit tests in `crates/cw-core/src/model.rs` cover language detection, display names and the text of other enums, and leave `as_str` and `parse` of this one out.

`crates/cw-wiki/tests/health.rs` runs the dead-code and other health checks on fixture repositories, and `crates/cw-wiki/tests/pipeline.rs` indexes fixtures end to end. Both run code that reads visibility, so a parser that marked everything private would probably change their results. Neither names the field in an assertion.

Left unprotected: the three stored names, the fall back to `Private` for unknown text, and each language's own rules for what counts as public.

## Gotchas

- `parse` never fails. Any text other than `public` or `crate` becomes `Private`, so a misspelled or new value is silently read as private.
- `Crate` is a middle level. Languages with no such idea (Go, Python) map onto `Public` and `Private` only.

## See also

- [[_index]]
- [[Model Module]]
