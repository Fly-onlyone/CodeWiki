---
tags: [core, openui-lang, module]
---

# Eval Module

> Static evaluation of a program into a tree of elements.

## What it does

Turns a parsed OpenUI Lang program into a tree of elements that a renderer can draw, and checks the program against a library of allowed components. Pictures in notes are static, so queries, mutations and actions do not exist here. Problems found along the way are collected with the error codes of the OpenUI Lang 1.0 specification. They never stop the rest of the document from rendering.

## Source

- `crates/openui-lang/src/eval.rs` — module `openui_lang::eval`

## How it works

`evaluate` takes a `Program` and a [[Library]]. A program with no statements gives a `parse-failed` error and no root. Otherwise it picks the entry: the statement named `root`. Without one, it takes the first statement that calls the library's root component and records a `no-root` warning. If nothing fits, it records a `no-root` error. `resolve` then evaluates the entry statement. A reference to another statement is resolved the same way, with a stack of the statements being evaluated. A statement already on the stack, or a stack 64 levels deep, is a cycle: it gives a `runtime-error` and null.

`eval` computes each expression into a [[Node]]: text, number, bool, list, map or element. It handles unary and binary operators (with short-circuit `&&` and `||`, which return an operand), ternaries, member access and indexing. A few built-in functions work on lists: `Count`, `Sum`, `Avg`, `Min`, `Max`, `First`, `Last`, `Round`, `Abs`, `Floor`, `Ceil`.

For a component call, `component` finds it in the library and maps positional arguments to parameters by order. A missing, null or wrongly typed required value is an error, and that component is dropped as null. The rest still renders. The result is a `Document` with the root node, the errors, and an `incomplete` flag for partial input.

## Items

- [[Node]] — A value of the evaluated tree: a literal, a list, a map or a component call.
- [[Kind]] — the type a component parameter expects.
- `pub struct Param` — one positional parameter of a component.
- `pub struct Component` — A component the library knows: its name and parameters.
- [[Library]] — the set of components a program may use.
- `pub enum Severity` — how serious a problem is. Only `Error` makes a document invalid; see `Document::is_valid`.
- `pub struct LangError` — A problem found while evaluating a program.
- `pub struct Document` — the result of evaluating a program: its tree and every problem found on the way.
- `const MAX_REF_DEPTH: usize` — references deeper than this are a cycle or a pathological program.
- `fn member(object: &Node, field: &str) -> Node` — `object.field`; on a list it plucks the field from every element.
- `pub fn evaluate(program: &Program, library: &Library) -> Document` — evaluate a parsed program against a library.

And 3 more private items with no comment.

## Depends on

- [[Node]] — uses `Node`, `as_list`, `display`, `truthy`
- [[Parser Module]] — uses `Expr`, `Program`
- [[Kind]] — uses `Kind`
- [[Library]] — uses `Library`

## Used by

- [[Library]] — from `Library`, `component`, `get`
- [[cw-illustrate]] — from `check`

## Tested by

7 tests inline in `crates/openui-lang/src/eval.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p openui-lang --lib eval::
cargo test -p codelore --test plugins
```

## What the tests protect

The inline tests hold the language rules of the evaluator. A statement may refer forward to one defined later, starting from `root`. The ternary example of the specification gives its value. The specification's error codes (`unknown-component`, `missing-required`, `excess-args`, `type-mismatch`) are reported, and a bad component becomes null while its siblings still render. A missing root is handled with a warning when a statement calls the library's root component, and with an error when nothing fits. Expressions are computed and a field of a list is plucked as a column. Actions and cycles are refused, and signatures print for prompts.

The plugin test suite touches this code only from the side. `picture_reference_follows_the_library` builds the picture library of `cw-illustrate`, which is a `Library` of this module, and checks that the reference given to agents (`pictures.md`) lists every component, tone and limit of that library, and that both `openui` examples in it pass `review` with no fault. So a change to how a `Library` is built or how `evaluate` judges a program can break those examples. The other plugin tests check manifests, hooks and skill wording, and say nothing about evaluation.

Left unprotected: the built-in list functions beyond what the expression test touches (`Min`, `Max`, `Avg`, `Round`, `Abs`, `Floor`, `Ceil`), short-circuit `&&` and `||` returning an operand, division by zero giving null, the depth limit for references, and the once-per-statement error report. A change there passes unless a case happens to use it.

## Gotchas

- A reference to a statement that does not exist evaluates to null without an error. A streamed program may simply not be finished.
- The entry must produce a component. Otherwise there is a `no-root` error and no root.
- Extra arguments are ignored with a warning. A text parameter also accepts a number.
- `Query`, `Mutation` and `Action` are refused with a warning. Unknown `@functions` give a warning and null.
- The same error is reported once per statement, not once per reference.
- Division and modulo by zero give null. `+` with text on either side joins text.

## See also

- [[_index]]
- [[openui-lang]]
