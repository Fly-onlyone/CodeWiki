---
tags: [core, openui-lang, module]
---

# Lexer Module

> Tokenizer for OpenUI Lang.

## What it does

The lexer turns OpenUI Lang source text into a flat list of `Token` values. OpenUI Lang is the small language a model uses to describe a user interface. The [[Parser Module]] reads this list instead of raw text. The token rules copy the reference implementation: newlines count as tokens, `//` and `#` start line comments, PascalCase words are component names, `$name` is a state variable, `@Name` is a function call. Characters it does not know are skipped.

## Source

- `crates/openui-lang/src/lexer.rs` — module `openui_lang::lexer`

## How it works

`tokenize` walks the characters once. Single characters map straight to a token. `=`, `!`, `>` and `<` look one character ahead to choose between `Equals` and `EqEq`, and so on. A single `&` or `|` is accepted as `And` or `Or`.

Words are read next. `true`, `false` and `null` become keyword tokens. A word that starts with an uppercase letter becomes `Type`, anything else becomes `Ident`.

Strings in double quotes are decoded by `unescape_json`, which handles the JSON escapes and surrogate pairs. Strings in single quotes support only `\n`, `\t` and a quoted character.

A `-` is part of a number only when a digit follows and the previous token is not a value. Otherwise it is `Minus`. The list always ends with `Eof`.

## Items

- [[Token]] — enum
- `fn is_word(c: char) -> bool` — private function, returns `bool`; called by `tokenize`, `word`.
- `fn unescape_json(body: &str) -> Option<String>` — decode a double-quoted string body with JSON escapes. Returns `None` when an escape is malformed, in which case the caller keeps the raw text.
- `pub fn tokenize(src: &str) -> Vec<Token>` — public function, returns `Vec<Token>`; called by `parse`.
- `fn punctuation(c: char) -> Token` — the token of a character that is a token by itself.
- `fn skip_line(chars: &[char], i: &mut usize)` — move `i` to the end of the line, which a comment runs to.
- `fn double_quoted(chars: &[char], i: &mut usize) -> Token` — A double-quoted string, from its opening quote.
- `fn single_quoted(chars: &[char], i: &mut usize) -> Token` — A single-quoted string, from its opening quote.
- `fn number_or_minus(chars: &[char], i: &mut usize, tokens: &mut Vec<Token>)` — A number, or the minus sign when it cannot start one.
- `fn word(chars: &[char], i: &mut usize) -> Token` — A word: a keyword, a component name or a reference to a statement.

And 1 more private item with no comment.

## Depends on

- [[Token]] — uses `Token`

## Used by

- [[Parser Module]] — from `parse`

## Tested by

3 tests inline in `crates/openui-lang/src/lexer.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p openui-lang --lib lexer::
cargo test -p codelore --test plugins
```

## What the tests protect

The inline tests pin the token rules on small inputs. A whole statement is tokenized into the expected tokens, with a `//` comment dropped and a JSON escape decoded. A minus is a negative number only when a digit follows and no value comes before it, so `a -5` stays subtraction, and `1.` gives a number and then a `Dot`. A number with an exponent such as `-1.5e2` is read whole. Strings are held to the rules in the Gotchas: single-quoted escapes, an unterminated string, a surrogate pair, and the raw text kept after a bad escape. State variables, `@` function names, `#` comments, `&&` as `And`, a single `|` as `Or`, and skipped unknown characters are checked too.

The plugin tests reach the lexer only once, from the side. `picture_reference_follows_the_library` reviews the two picture examples of the reference, which are tokenized on the way, and expects no fault. It says nothing about how the lexer treats odd input.

Left unprotected: the two-character operators `==`, `!=`, `>=` and `<=`, a `$` or `@` with no word after it (it is skipped), a number with a bare exponent such as `1e` (it becomes NaN), an escape cut short, and a lone high surrogate. A change in these would pass.

## Gotchas

- A string with a malformed escape keeps its raw text; it is not an error.
- An unterminated string runs to the end of the input. This lets streamed, half-finished text still tokenize.
- `a -5` is `a`, `Minus`, `5`: the minus is subtraction because it follows a value. `[-1]` gives the number `-1`.
- `1.` gives a number and then a `Dot`: a decimal point needs a digit after it.
- Unknown characters, such as emoji, vanish without any message.
- A word is made of ASCII letters, digits and `_`, and cannot start with a digit. A non-ASCII letter ends the word and is then skipped.
- A word is `Type` only when its first letter is an uppercase ASCII letter; `true`, `false` and `null` are keywords first.

## See also

- [[_index]]
- [[openui-lang]]
