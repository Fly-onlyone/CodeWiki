---
tags: [core, openui-lang]
---

# Library

> The set of components a program may use.

## What it does

A `Library` lists the components an illustration may use. Each component has a name and an ordered list of parameters, and each parameter has a [[Kind]] and a required flag. The evaluator checks every component call against it. The same library also prints the component signatures that go into the model's prompt, so the model and the checker agree on one definition. Positional arguments map to parameters by order.

## Source

- `crates/openui-lang/src/eval.rs` — definition of `Library`

## How it works

`Library::new` takes an optional root component name. `component` adds one entry and returns the library, so calls chain. Entries sit in a sorted map, so `names` and `signatures` come out in alphabetical order.

`get` looks up a component by name; the evaluator calls it for each call in the program. `signatures` writes one line per component, such as `Stat(label: string, value: string, trend?: string)`. A required parameter has no `?`.

The root name is the fallback entry. When a program has no `root` statement, `evaluate` uses the first statement that calls this component. [[cw-illustrate]] builds the real library.

## Items

Declared as `pub struct Library`.

Members:

- `pub fn new(root: Option<&'static str>) -> Self` — an empty library. `root` names the component that may serve as the entry when a program has no `root` statement.
- `pub fn component(mut self, name: &'static str, params: &[(&'static str, Kind, bool)]) -> Self` — add a component. `params` lists `(name, kind, required)`.
- `pub fn get(&self, name: &str) -> Option<&Component>` — the component called `name`, if the library has one.
- `pub fn names(&self) -> impl Iterator<Item = &'static str> + '_` — the names of all components, in sorted order.
- `pub fn signatures(&self) -> String` — one line per component, in the signature form the specification uses in prompts: `Stat(label: string, value: string, trend?: string)`.

## Depends on

- [[Eval Module]] — uses `Component`, `Param`
- [[Kind]] — uses `Kind`

## Used by

- [[Eval Module]] — from `Evaluator`, `evaluate`
- [[cw-illustrate]] — from `library`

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

The inline tests of the evaluator build a small library and run programs against it. They hold that a component call is checked against the library, that an unknown or badly used component gives the error codes of the specification, that a missing root falls back to the library's root component with a warning, and that `signatures` prints the one-line form for prompts. The plugin test goes further: it takes the real library of [[cw-illustrate]] and requires the picture reference that agents read to list every component, tone and limit, and every example in it to pass review. So the prompt text and the checker cannot drift apart. The explanation tests send pictures through the same checker, and show that a bad picture is refused with its faults named.

Left unprotected: that signatures and names come out in alphabetical order, that adding a component with an existing name replaces the old one, and that required parameters must come first. No test names those.

## Gotchas

- Parameters are positional. Their order in `component` is the order the model must write its arguments, and required ones must come first.
- Adding a component with an existing name replaces the old one.
- Names are `&'static str`, so a library can only be built from compiled-in names.

## See also

- [[_index]]
- [[Eval Module]]
