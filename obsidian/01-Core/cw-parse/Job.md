---
tags: [core, cw-parse]
---

# Job

> `Job` struct defined in `cw_parse::actions`.

## What it does

`Job` is one job of a GitHub Actions workflow file, read into plain facts. A workflow file is YAML under `.github/workflows`; CodeLore reads it to write the notes about CI. A `Job` holds the job's id and name, the jobs it waits for, the runner, the matrix, a reusable workflow it calls, its steps, and the names (never the values) of the secrets and variables it uses.

## Source

- `crates/cw-parse/src/actions.rs` — definition of `Job`

## How it works

`parse_workflow` reads the YAML text into a tree and `workflow_of` turns each entry under `jobs:` into a `Job` with `job_of`, in the order of the file.

- `needs` is a string or a list, and both become a list.
- `runs_on` may be a string, a list (joined with commas) or a mapping with a group and labels. An empty list, or a mapping with neither, gives `None`.
- The matrix keeps each key with its values as text, with numbers as written in the file. `include` and `exclude` show only how many entries they hold, and a matrix that is one expression is kept whole under an empty key.
- A job that calls a reusable workflow keeps its `uses` and has no steps.
- Each step keeps its name, `uses`, `run` text and working directory as written. A step that is not a mapping is dropped.
- Secret names come from the job's own `secrets:` (its keys, or `inherit`) and from `${{ }}` expressions anywhere in the job, and from the whole value of an `if:` key. Variable names come from `env:` of the job and of its steps.

Names are listed once, in the order of first appearance.

## Items

Declared as `pub struct Job`.

## Depends on

- [[Actions Module]] — uses `Step`

## Used by

- [[cw-wiki]] — from `job_lines`
- [[Actions Module]] — from `job_of`
- [[Workflows Module]] — from `job_facts`
- [[Workflow]] — from `Workflow`

## Tested by

40 tests inline in `crates/cw-parse/src/actions.rs`.

- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook.rs`
- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`
- and 5 more

```sh
cargo test -p cw-parse --lib actions::tests::
cargo test -p codelore --test hook
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests of the parser in `crates/cw-parse/src/actions/tests.rs` guard how jobs read. They cover `needs` as a string and a list, the order of jobs, every shape of `runs-on` (including one with no usable value), the forms of a matrix with numbers kept as written and a null written as `null`, a job that calls a reusable workflow, steps with `run` and `uses` (a step that is no mapping is dropped), secrets read only from expressions, env names in file order, and working directories from defaults, jobs and steps. They also check that no value of `env`, `with` or `secrets` is kept, even from a file that also has names and runners, that aliases and merge keys work as YAML says, that a name that is a number or a boolean reads as text, and that a job with tens of thousands of names reads at once.

The other test files that reach this type only run the code around it. The pipeline tests of `cw-wiki` read workflows through a whole sync, and the hook and plugin tests start the binary or read plugin files and skill texts. None of them pins down the shape of a `Job`.

Left unprotected: real workflows with unusual expressions in `runs-on`, and a `Job` made from a file the parser reads only in part.

## Gotchas

- A secret used in a way that is not an expression (for instance in a plain `run` text with no braces) is not found.
- An alias copies a scalar wherever it is used, so an alias of an `env` value into a name shows that value; this follows the YAML, and the tests say so.
- A `Job` is made only from a file that read well: a broken file gives a `Workflow` with a `problem` and no jobs.
- Steps that are not mappings are dropped.
- `include` and `exclude` of a matrix show a count, not their entries.

## See also

- [[_index]]
- [[Actions Module]]
