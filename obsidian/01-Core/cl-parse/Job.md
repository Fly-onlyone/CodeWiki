---
tags: [core, cl-parse]
---

# Job

> `Job` is one job of a GitHub Actions workflow file, read into plain facts.

## What it does

`Job` is one job of a GitHub Actions workflow file, read into plain facts. A workflow file is YAML under `.github/workflows`; CodeLore reads it to write the notes about CI. A `Job` holds the job's id and name, the jobs it waits for, the runner, the matrix, a reusable workflow it calls, its steps, and the names (never the values) of the secrets and variables it uses.

## Source

- `crates/cl-parse/src/actions.rs` — definition of `Job`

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

- [[cl-wiki]] — from `job_lines`
- [[Actions Module]] — from `job_of`
- [[Workflows Module]] — from `job_facts`
- [[Workflow]] — from `Workflow`

## Tested by

40 tests in `crates/cl-parse/src/actions/tests.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/opening.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`
- and 7 more

```sh
cargo test -p cl-parse --lib actions::tests::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The parser tests in `crates/cl-parse/src/actions/tests.rs` guard how a job reads. They cover `needs` as a string and a list, the order of jobs, the shapes of `runs-on` (including ones with no usable value), the forms of a matrix with numbers kept as written, a job that calls a reusable workflow, steps with `run` and `uses`, secrets read only from expressions, env names in file order, and working directories. A step that is not a mapping is dropped. No value of `env`, `with` or `secrets` is kept. Aliases and merge keys work as YAML says, and the time to read a job with tens of thousands of names grows about with their number.

The pipeline tests in `crates/cl-wiki/tests/pipeline/workflows.rs` check a job as the CI note shows it: the line for each job with its runner, dependencies, matrix, called workflow, secret and variable names and step commands. They also check that hostile or very long text in a job cannot break the note, and that a note lists only a limited number of jobs and steps and counts the rest. The other test files, the link tests among them, run a sync without reading anything about a job.

Left unprotected: a `runs-on` mapping that names a group but no labels, and a `secrets:` value that is a string other than `inherit`.

## Gotchas

- A secret used in a way that is not an expression (for instance in a plain `run` text with no braces) is not found.
- An alias copies a scalar wherever it is used, so an alias of an `env` value into a name shows that value; this follows the YAML, and the tests say so.
- A `Job` is made only from a file that read well: a broken file gives a `Workflow` with a `problem` and no jobs.
- Steps that are not mappings are dropped.
- `include` and `exclude` of a matrix show a count, not their entries.

## See also

- [[_index]]
- [[Actions Module]]
