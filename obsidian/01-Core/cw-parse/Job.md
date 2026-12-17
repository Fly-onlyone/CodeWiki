---
tags: [core, cw-parse]
---

# Job

> `Job` struct defined in `cw_parse::actions`.

## What it does

`Job` is one job of a GitHub Actions workflow file, read into plain facts. A workflow file is YAML under `.github/workflows`; CodeWiki reads it to write the notes about CI. A `Job` holds the job's id and name, the jobs it waits for, the runner, the matrix, a reusable workflow it calls, its steps, and the names (never the values) of the secrets and variables it uses.

## Source

- `crates/cw-parse/src/actions.rs` — definition of `Job`

## How it works

`parse_workflow` reads the YAML text into a tree and `workflow_of` turns each entry under `jobs:` into a `Job` with `job_of`, in the order of the file. `needs` is a string or a list, and both become a list. `runs_on` may be a string, a list (joined with commas) or a mapping with a group and labels. The matrix keeps each key with its values as text, and `include` and `exclude` show only how many entries they hold. Each step keeps its name, `uses`, `run` text and working directory as written. Secret names are found only inside `${{ }}` expressions and in `if:` values, and variable names come from `env:` of the job and its steps. Names are listed once, in order of first appearance.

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

- [[Tests of codewiki (hook.rs)]] — `crates/codewiki/tests/hook.rs`
- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`
- and 5 more

```sh
cargo test -p cw-parse --lib actions::tests::
cargo test -p codewiki --test hook
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests of the parser in `crates/cw-parse/src/actions/tests.rs` guard how jobs read. They cover `needs` as a string and a list, the order of jobs, every shape of `runs-on` (including one with no usable value), the forms of a matrix with numbers kept as written, a job that calls a reusable workflow, steps with `run` and `uses`, secrets read only from expressions, env names in file order, working directories from defaults, jobs and steps, and that no value of `env`, `with` or `secrets` is kept. They also check that aliases and merge keys work as YAML says, that a name which is a number or a boolean reads as text, and that a job with tens of thousands of names reads at once.

The other test files that reach this type only run the code around it. The briefing, pipeline, explanation, hook and plugin tests run a scan or an update, or start the binary on a project with no workflow file, and the health tests do the same on Rust fixtures, so none of them pins down the shape of a `Job`. Real workflows with unusual expressions in `runs-on` are not covered beyond the cases above.

## Gotchas

- A secret used in a way that is not an expression (for instance in a plain `run` text with no braces) is not found.
- An alias copies a scalar wherever it is used, so an alias of an `env` value into a name shows that value; this follows the YAML, and the tests say so.
- A `Job` is made only from a file that read well: a broken file gives a `Workflow` with a `problem` and no jobs.
- Steps that are not mappings are dropped.

## See also

- [[_index]]
- [[Actions Module]]
