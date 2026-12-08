---
tags: [core, openui-lang]
---

# Kind

> The type a component parameter expects.

## What it does

`Kind` names the type of one component parameter: `Text`, `Number`, `Bool`, `List`, `Element` or `Any`. A [[Library]] stores a `Kind` for each parameter, and the evaluator checks every argument against it. The same value also decides the type word printed in prompt signatures.

## Source

- `crates/openui-lang/src/eval.rs` — definition of `Kind`

## How it works

When a component call is evaluated, each argument value goes through `matches_kind` with the parameter's `Kind`. A mismatch gives a `type-mismatch` error, and a required parameter then drops the whole component.

`Library::signatures` maps each `Kind` to a word for the prompt: `Text` is `string`, `Number` is `number`, `Bool` is `boolean`, `List` is `array`, `Element` is `component`, `Any` is `any`.

## Items

Declared as `pub enum Kind`.

## Used by

- [[Eval Module]] — from `Param`, `matches_kind`
- [[Library]] — from `component`, `signatures`

## Tested by

7 tests inline in `crates/openui-lang/src/eval.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/explanations.rs`

```sh
cargo test -p openui-lang --lib eval::
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test explanations
```

## What the tests protect

No test is about `Kind` alone. The inline tests of the evaluator run components whose parameters have kinds, and the error-code test shows that a wrongly typed value gives a type error and that the component is dropped while the rest renders. The prompt-signature test shows the type words printed for kinds. The plugin test, which checks that the picture reference follows the library, and the explanation tests, which submit pictures, use kinds only through real picture programs.

Left unprotected: that `Text` takes a number, that `List` does not check its items, that `Any` takes everything, and that `Element` takes only a component. Each of these could change and a test might not notice.

## Gotchas

- `Text` also accepts a number. A numeric value passes where a string is expected.
- `List` accepts a list of anything; it does not check the items.
- `Element` accepts only one component. A reference that resolves to nothing is `Null`, and `Null` never reaches this check: it counts as missing.

## See also

- [[_index]]
- [[Eval Module]]
