---
tags: [core, cw-core]
---

# Confidence

> How sure the resolver is that an edge is real.

## What it does

A three-level grade on every edge of the code graph. CodeLore resolves names without a compiler, so a call or reference may point at the wrong target. Each edge records how sure the [[Resolver]] was, and queries and risk scores weight edges by it.

## Source

- `crates/cw-core/src/model.rs` — definition of `Confidence`

## How it works

The levels:

- `High`: resolved through an explicit path or import. Weight 1.0.
- `Medium`: matched by bare name, with one candidate in scope. Weight 0.6.
- `Low`: matched by bare name, with several candidates. Weight 0.25.

`weight` gives that number. The type derives ordering, with `Low` first and `High` last, so `High > Low`. `as_str` gives "high", "medium" or "low", and `parse` converts back from the text stored in the index; [[Store Module]] calls `parse` when it reads an edge row. Serde writes the same lowercase names.

## Items

Declared as `pub enum Confidence`.

Members:

- `pub fn weight(self) -> f64` — the weight an edge of this confidence gets in graph measures: 0.25 low, 0.6 medium, 1.0 high.
- `pub fn as_str(self) -> &'static str` — the lowercase name of the confidence, as it is stored. `Confidence::parse` reads it back.
- `pub fn parse(s: &str) -> Self` — the confidence of a name written by `Confidence::as_str`; any other text gives `Low`.

## Used by

- [[cw-parse]] — from `by_bare_name`, `c_bare_name`, `rust_bare_name`, `scan_bare_name`
- [[Edges Module]] — from `Found`, `add`
- [[Model Module]] — from `Edge`
- [[Store Module]] — from `edge_from_row`
- [[Scan Module]] — from `edge_of`
- [[Resolver]] — from `Resolver`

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

The tests that name `Confidence` are narrow.

An inline test checks the text form: `Medium` written by `as_str` is read back by `parse` as `Medium`, and `High` compares greater than `Low`, which is the ordering that the variant order gives.

An integration test in the health suite indexes a small repository and checks a single case: a call to a method that exists on a type from another library (a `retain` on a vector), matched only by bare name against the one `retain` of the repository, is stored with `Low` confidence. That keeps a guess from being graded higher than it deserves. The test then checks that such a guess does not make a file look like part of a dependency cycle, while two sibling files that really call each other do. The pipeline test file that explains notes runs through the same crate but never asserts the grade of an edge.

What they leave unprotected: the numbers in `weight` (1.0, 0.6 and 0.25) have no test, so a change to them would shift every ranking built from edges without any test noticing. The rule that `parse` turns unknown text into `Low` is not pinned. The `High` and `Medium` outcomes of the resolver are only exercised as a by-product of other tests.

## Gotchas

- `parse` turns any unknown text into `Low`, the safest reading. A typo in stored data never raises confidence.
- The weights are plain numbers in `weight`; changing them changes every ranking built from edges.
- The variant order (`Low`, `Medium`, `High`) defines the comparison. Do not reorder the variants.

## See also

- [[_index]]
- [[Model Module]]
