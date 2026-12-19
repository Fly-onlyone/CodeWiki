---
tags: [core, openui-lang]
---

# Node

> A value of the evaluated tree: a literal, a list, a map or a component call.

## What it does

`Node` is a value in an evaluated illustration. It is `Null`, a bool, a number, text, a list, a map, or an `Element`, which is a named component with its props. The tree of `Node` values is what the evaluator hands to the renderer. The crate itself draws nothing: callers such as [[cw-illustrate]] and the [[Illustration Module]] walk the tree.

## Source

- `crates/openui-lang/src/eval.rs` — definition of `Node`

## How it works

The evaluator builds a `Node` for every expression. Literals map directly. A component call becomes `Element` with props keyed by parameter name.

Helpers read nodes. `as_text` returns the string of a `Text` node. `as_list` returns the items of a `List`, or an empty slice for any other node, so callers need no match.

Two private helpers serve the evaluator. `truthy` decides conditions: `Null`, `false`, `0`, NaN and empty text are false, and everything else is true. `display` gives the text used when `+` joins strings; numbers print through `format_number`.

## Items

Declared as `pub enum Node`.

Members:

- `pub fn as_text(&self) -> Option<&str>` — the text of a `Text` node; `None` for any other node.
- `pub fn as_list(&self) -> &[Node]` — the items of a `List` node; empty for any other node.
- `fn display(&self) -> String` — text form used by string concatenation.

And 1 more private item with no comment.

## Depends on

- [[Parser Module]] — uses `format_number`

## Used by

- [[Eval Module]] — from `Document`, `binary`, `component`, `eval`
- [[cw-illustrate]] — from `Props`, `element`, `review`, `text`
- [[codelore-app]] — from `AppView`, `Page`, `open_note_as`
- [[Illustration Module]] — from `Props`, `list_of`, `render`

## Tested by

7 tests inline in `crates/openui-lang/src/eval.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p openui-lang --lib eval::
cargo test -p codelore --test plugins
```

## What the tests protect

The inline tests of the evaluator read the tree through `Node`: forward references resolve to the right elements, the ternary example gives the right element for a true and a false state variable, expressions are computed, a field of a list is plucked as a column, and numbers joined into text print as `6.5`. They show that the tree has the shape a renderer expects.

The plugin test `picture_reference_follows_the_library` only runs the two picture examples of the reference through the review, which evaluates them into nodes and expects no fault. It checks no node value. The other plugin tests do not touch nodes.

Left unprotected: `truthy` on empty text, empty lists, maps and NaN, `display` giving an empty string for `Null`, lists, maps and elements when `+` joins text, and `as_text` on a node that is not text. A change in any of these passes unless an expression test happens to touch it.

## Gotchas

- `display` returns an empty string for `Null`, lists, maps and elements, so joining one of them into text adds nothing.
- An empty list, an empty map and any element count as true.
- `Node` derives `PartialEq` on `f64`, so two NaN numbers are not equal.

## See also

- [[_index]]
- [[Eval Module]]
