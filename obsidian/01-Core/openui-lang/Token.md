---
tags: [core, openui-lang]
---

# Token

> `Token` is one word of OpenUI Lang, the small text language CodeLore uses to describe pictures in notes.

## What it does

`Token` is one word of OpenUI Lang, the small text language CodeLore uses to describe pictures in notes. `tokenize` cuts the source text into tokens, and the parser reads them. The lexer follows the token rules of the reference implementation: newlines count, `//` and `#` start line comments, PascalCase words are component names, `$name` is a state variable and `@Name` is a built-in function call.

## Source

- `crates/openui-lang/src/lexer.rs` — definition of `Token`

## How it works

`tokenize` walks the characters once. Spaces are skipped, a newline becomes `Newline`, and brackets, commas, colons and operators become their own variants. `=`, `!`, `>` and `<` look one character ahead to make `==`, `!=`, `>=` and `<=`. A single `&` or `|` is accepted as And or Or. Strings can use double quotes (JSON escapes, including surrogate pairs) or single quotes. A number may carry a sign, a fraction and an exponent. `word` decides the rest: `true`, `false` and `null` are keywords, a word starting with a capital is a `Type` (component name), any other word is an `Ident` (a reference to another statement). The output always ends with `Eof`.

## Items

Declared as `pub enum Token`.

## Used by

- [[Lexer Module]] — from `double_quoted`, `number_or_minus`, `punctuation`, `single_quoted`
- [[Parser Module]] — from `ExprParser`, `cur`, `eat`, `infix_prec`

## Tested by

3 tests inline in `crates/openui-lang/src/lexer.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p openui-lang --lib lexer::
cargo test -p codelore --test plugins
```

## What the tests protect

Three tests inside the lexer check a full statement, the difference between a negative number and subtraction, and strings, variables, comments, operators and skipped characters. The plugin test `picture_reference_follows_the_library` runs the two picture examples through the review, so tokens are produced in passing; it checks no token. Tokens carry no positions, so nothing checks those.

Left unprotected: the variants `EqEq`, `NotEq`, `GreaterEq` and `LessEq` are never asserted, and nothing tests a very long input.

## Gotchas

- A minus sign is part of a number only when it cannot be subtraction: after a value it is always `Minus`.
- A string that is not closed (streamed input) runs to the end, and a bad escape keeps the raw text. Neither is an error.
- Unknown characters are skipped silently.
- A number that cannot be parsed becomes NaN.

## See also

- [[_index]]
- [[Lexer Module]]
