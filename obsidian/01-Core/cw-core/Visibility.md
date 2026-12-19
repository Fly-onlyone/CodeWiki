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

No test checks `as_str` or `parse` of `Visibility` itself. The unit tests in `crates/cw-core/src/model.rs` leave this enum out.

`crates/cw-wiki/tests/health.rs` uses visibility through the dead-code check, and its fixtures state the rules: a public function of a library is never reported dead, a public function in a binary crate is only a possible dead one, and private unused items are likely dead. A parser that marked everything private or everything public would fail these. `crates/cw-wiki/tests/pipeline/explained.rs` expects the item lists of a note to call a private function "private function". Neither suite names the stored text.

Left unprotected: the three stored names, the fall back to `Private` for unknown text, `Crate` as a level, and each language's own rules for what counts as public.

## Gotchas

- `parse` never fails. Any text other than `public` or `crate` becomes `Private`, so a misspelled or new value is silently read as private.
- `Crate` is a middle level. In Rust it stands for a restricted `pub`, such as `pub(crate)`. Do not assume every language uses it; check its parser's `visibility` helper.

## See also

- [[_index]]
- [[Model Module]]
