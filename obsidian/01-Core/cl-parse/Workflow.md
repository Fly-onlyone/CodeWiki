---
tags: [core, cl-parse]
---

# Workflow

> One workflow file as facts, every list in the order of the file.

## What it does

`Workflow` is the result of reading one GitHub Actions workflow file. It holds the workflow's name, its triggers, its jobs with their steps, the names of the variables set at the top level, a default working directory, and a `problem` when the file could not be read. The CI notes of the wiki are written from it, and the [[Scan Module]] stores one for each file under `.github/workflows`.

It holds names and text as written, never the value of a secret or a variable. Every list keeps the order of the file.

## Source

- `crates/cl-parse/src/actions.rs` — definition of `Workflow`

## How it works

`parse_workflow` in the [[Actions Module]] builds a `Workflow` from the text of a file. When the file is empty, too large, not YAML or not a mapping, the result is a `Workflow` with only `problem` set and every other field empty. A reader can therefore test `problem` first and trust the other fields only when it is `None`.

When the file reads, `workflow_of` fills the fields: `name`, `triggers` from `on:`, `jobs` from `jobs:`, `env` as the names of the top-level variables, and `working_directory` from `defaults.run.working-directory`. A `Job` and a `Step` carry the same kind of facts one level down.

## Items

Declared as `pub struct Workflow`.

## Depends on

- [[Job]] — uses `Job`
- [[Trigger]] — uses `Trigger`

## Used by

- [[Actions Module]] — from `parse_workflow`, `read`, `too_large`, `workflow_of`
- [[Scan Module]] — from `WorkflowFile`, `problem_of`
- [[Workflows Module]] — from `WorkflowItem`, `job_facts`
- [[cl-wiki]] — from `job_lines`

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

The tests in `crates/cl-parse/src/actions/tests.rs` build a `Workflow` from small YAML texts and compare its fields. They hold that triggers and jobs follow the order of the file. A problem leaves every other field empty and never quotes the file. No value of `env`, `with` or `secrets` appears in the result. A file over the size limit, one with an alias bomb, or one nested too deep gives a problem instead of hanging. Line endings do not change the size limit or the result.

The pipeline tests of `cl-wiki` check what the CI notes make of a `Workflow`: a note for each file with its triggers and jobs, a note that says so when the file cannot be read, links from a job to a script or a called workflow, caps on long lists, and the same notes with either line ending. A link test syncs one workflow file but only checks that the home note promises no architecture flows that are not there. Most other test files that reach this type run a sync on repositories with no workflow file.

Some files only share the name: in the explanation tests, the workflow kind of a wiki note is not this struct.

Left unprotected: a top-level `env:` or `defaults:` in an unusual shape is only partly tried, and a field added later is held by nothing until a test names it.

## Gotchas

- A `Workflow` with a `problem` is the whole result for that file. Do not read its empty lists as "this workflow has no jobs".
- An alias copies a scalar to every place that uses it. A value of `env:` aliased into `name:` shows in the name.
- `working_directory` is the default of the workflow only. A job and a step have their own, each as written.
- The key `on` is looked up first, then the key `true`; a file with neither has no triggers and no problem.

## See also

- [[_index]]
- [[Actions Module]]
