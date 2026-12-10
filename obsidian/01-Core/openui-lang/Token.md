---
tags: [core, openui-lang]
---

# Token

> `Token` enum defined in `openui_lang::lexer`.

## Source

- `crates/openui-lang/src/lexer.rs` — definition of `Token`

## Items

Declared as `pub enum Token`.

## Used by

- [[Lexer Module]] — from `double_quoted`, `number_or_minus`, `punctuation`, `single_quoted`
- [[Parser Module]] — from `ExprParser`, `cur`, `eat`, `infix_prec`

## Tested by

3 tests inline in `crates/openui-lang/src/lexer.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/explanations.rs`

```sh
cargo test -p openui-lang --lib lexer::
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test explanations
```

## See also

- [[_index]]
- [[Lexer Module]]
