---
tags: [core, cl-wiki]
---

# Repo

> Lookup tables over the scanned facts.

## What it does

A read-only index over one scan of the repository. The scan gives flat lists of symbols and edges. `Repo` turns them into maps so planning and rendering can ask quick questions: who are the children of a symbol, which calls does it make, which unit holds it, how important is it, which types implement a trait. It also holds the name of the repository's folder, its units (crates or packages), what its build files say about outside packages, the test map (which tests exist and which code they reach), and the workflow files read once for the planner and the renderer.

## Source

- `crates/cl-wiki/src/plan.rs` — definition of `Repo`

## How it works

`Repo::new` builds the tables from facts alone, with an empty `Packages` and an empty test map. `Repo::at` also reads manifests from the checked-out folder through one reader function: it finds the units, calls `Packages::read` with the reader, and builds the test map. Both go through `build`, which loops once over symbols (by name, children by parent) and once over edges (outgoing, incoming, and implementors for `Implements` edges). Rank comes from the page rank in the metrics.

The `units`, `packages` and test map fields are public. Code that needs only those, such as `declared` and `describe` in [[Manifests Module]], takes them as arguments, so it does not need a whole `Repo`.

`calls_from` keeps only call edges, orders them by call site and keeps each callee once. `unit_of` finds the unit by symbol, or by Rust path when the symbol is unknown.

`top_modules` and `module_count` are asked once for each unit, so `modules_of` makes one pass over the symbols the first time and keeps the module symbols of each unit, in the order of the facts. It leaves out modules that hold tests alone: Go packages of tests, and, for languages other than Rust and C#, a test file such as `cart.test.ts` in a unit that is not a test project (`is_test_module`, which also looks at what the module holds). `module_count` counts that list without `__init__` files. `top_modules` for a Rust unit lists the module children of its root. Otherwise it takes the cached list and drops the root and modules nested in another module of the unit.

`is_test` decides what gets no note. A path with a test segment counts in any language. For languages other than Rust, a test file, a file in a test unit, or generated code also counts.

## Items

Declared as `pub struct Repo<'a>`.

Members:

- `pub fn new(facts: &'a RepoFacts, metrics: &'a [(String, NodeMetrics)]) -> Self` — lookup tables from facts alone. Units outside Rust are named from the layout only; use `Repo::at` to also read their manifests.
- `pub fn at(root: &Path, facts: &'a RepoFacts, metrics: &'a [(String, NodeMetrics)]) -> Self` — lookup tables for the repository checked out at `root`.
- `build` — private method, returns `Self`; called by `Repo::at`, `Repo::new`.
- `fn modules_of(&self, unit: &str) -> &[&'a Symbol]` — the module symbols of the unit named `unit`, in the order of the facts, without modules of tests alone.
- `pub fn calls_from(&self, qualified: &str) -> Vec<&'a Edge>` — the calls `qualified` makes, in the order they stand in its source, each callee once.
- `pub fn unit_index(&self, qualified: &str) -> Option<usize>` — index of the unit that holds the symbol named `qualified`.
- `pub fn unit_of(&self, qualified: &str) -> Option<&Unit>` — the unit that holds the symbol named `qualified`.
- `pub fn top_modules(&self, unit: &Unit) -> Vec<&'a Symbol>` — modules directly below the top of `unit`, in name order.
- `pub fn module_count(&self, unit: &Unit) -> usize` — number of source modules in `unit`. A package's `__init__` file is the package itself, not one of its modules.
- `pub fn descendants(&self, qualified: &str) -> usize` — number of symbols nested anywhere below `qualified`.
- `fn is_go_test_package(&self, module: &Symbol) -> bool` — true for a Go package that holds tests alone (an external test package, or a folder of `_test.go` files): no part of the code.
- `fn is_test_module(&self, unit: &Unit, module: &Symbol) -> bool` — true for a module of `unit` that holds tests alone, such as a file `cart.test.ts`: it is no part of what the unit is made of. A project of tests is made of nothing else, and a C# project is one or is not, as a whole. A namespace is recorded with the first of its files, so what it holds counts as well.
- `pub fn is_test(&self, symbol: &Symbol) -> bool` — true for test code, which gets no notes of its own. Generated Go code is kept out the same way: its symbols exist and are called, but a note about code nobody writes would rank among those that matter.
- `pub fn rank_of(&self, qualified: &str) -> f64` — public method, returns `f64`; called by `Repo::subtree_rank`.
- `pub fn children_of(&self, qualified: &str) -> &[&'a Symbol]` — public method, returns `&[&'a Symbol]`; called by `Repo::descendants`, `Repo::is_test_module`, `Repo::subtree_rank`, `Repo::top_modules`.
- `pub fn subtree_rank(&self, qualified: &str) -> f64` — rank of a symbol plus everything nested in it.

## Depends on

- [[Units]] — uses `Units`, `index_of`, `rust_index`
- [[Manifests Module]] — uses `Packages`, `read`
- [[Testmap Module]] — uses `TestMap`, `test_map_of`
- [[Workflows Module]] — uses `WorkflowView`, `new`
- [[Unit]] — uses `Unit`, `is_rust`
- [[Model Module]] — uses `Edge`
- [[Store Module]] — uses `NodeMetrics`
- [[Go Module]] — uses `GENERATED_ATTR`

## Used by

- [[Stages Module]] — from `build_note`, `crate_flow_note`, `file_notes`, `integration_notes`
- [[Commands Module]] — from `c_commands`, `dotnet_commands`, `go_commands`, `java_commands`
- [[cl-wiki]] — from `reading_path`, `render_crate`, `render_module`, `render_pattern`
- [[Plan Module]] — from `enclosing_module`, `plan`, `startup_messages`
- [[RenderCtx]] — from `RenderCtx`, `new`
- [[Generate Module]] — from `generate_with`
- [[Sync Module]] — from `describe_packages`
- [[Render Module]] — from `top_children`

## Tested by

2 tests inline in `crates/cl-wiki/src/plan.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --lib plan::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

`Repo` is held by an inline test in `crates/cl-wiki/src/plan.rs` and by the suites that generate whole wikis for fixture repositories.

The inline test builds a repository of npm packages, a Python package, and a Go folder with a test-only subfolder, and checks that `module_count` and `top_modules` give what a pass over all symbols gives. That keeps the cached module list a pure speed-up.

Through the larger suites, the tests hold what the lookups promise when notes are planned: the right unit and module for each symbol, the calls of a function listed in source order, and test code getting no notes. A package's note counts its modules and lists its files without its test files. A Python package without `__init__` files is one unit, a Python `src` layout resolves its imports, and a pnpm workspace gets a unit for each package. Notes follow their unit when it changes folder, when a package is renamed, or when a Python module path changes. The test map built by `Repo::at` shows in the suite notes and `Tested by` sections: a crate with no tests of its own says whether tests lie within three steps, and a file of tests beside the code gets a suite note.

The health, decisions and agent-docs suites use the repository only as the base of the vault they check.

Left unprotected: I found no test that checks `rank_of` for an unknown symbol, the order of `children_of` (the code never sorts) or generated Go code.

## Gotchas

- `Repo::new` names non-Rust units from layout only and has an empty test map. Use `Repo::at` when manifests or tests matter.
- `rank_of` returns 0 for an unknown symbol, not an error.
- `module_count` skips `__init__` files, because a Python package's `__init__` is the package, not one of its modules.
- `children` is built in fact order. The field doc says name order, but the code never sorts. Callers that need an order sort themselves.
- Generated Go code counts as test code in `is_test`. It stays in the index and keeps its calls, but gets no note. Generated Rust is not filtered this way.

## See also

- [[_index]]
- [[Plan Module]]
