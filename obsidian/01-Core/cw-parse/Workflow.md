---
tags: [core, cw-parse]
---

# Workflow

> One workflow file as facts, every list in the order of the file.

## What it does

`Workflow` is the result of reading one GitHub Actions workflow file. It holds the workflow's name, its triggers, its jobs with their steps, the names of the variables set at the top level, a default working directory, and a `problem` when the file could not be read. The CI notes of the wiki are written from it, and the [[Scan Module]] stores one for each file under `.github/workflows`.

It holds names and text as written, never the value of a secret or a variable. Every list keeps the order of the file.

## Source

- `crates/cw-parse/src/actions.rs` — definition of `Workflow`

## How it works

`parse_workflow` in the [[Actions Module]] builds a `Workflow` from the text of a file. When the file is empty, too large, not YAML or not a mapping, the result is a `Workflow` with only `problem` set and every other field empty. A reader can therefore test `problem` first and trust the other fields only when it is `None`.

When the file reads, `workflow_of` fills the fields: `name`, `triggers` from `on:`, `jobs` from `jobs:`, `env` as the names of the top-level variables, and `working_directory` from `defaults.run.working-directory`. A `Job` and a `Step` carry the same kind of facts one level down.

## Items

Declared as `pub struct Workflow`.

## Depends on

- [[Job]] — uses `Job`
- [[Trigger]] — uses `Trigger`

## Used by

- [[Actions Module]] — from `a_typical_pair_of_workflows_reads_as_it_is_written`, `events`, `keys_that_are_sequences_mappings_or_aliases`, `parse_workflow`
- [[Scan Module]] — from `WorkflowFile`, `problem_of`
- [[Workflows Module]] — from `WorkflowItem`, `job_facts`
- [[cw-wiki]] — from `job_lines`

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

The tests inline in `crates/cw-parse/src/actions.rs` (kept in `crates/cw-parse/src/actions/tests.rs`) build a `Workflow` from small YAML texts and compare its fields. They hold that the order of triggers and jobs follows the file, that a problem leaves every other field empty and never quotes the file, that no value of `env`, `with` or `secrets` appears in the result, and that a file over the size limit, one with an alias bomb, or one nested too deep gives a problem quickly. The working directories of the workflow, a job and a step are kept as written.

Some of the listed test files only share the name or scan a repository without a workflow. In `crates/codelore/tests/plugins.rs` and the explanation tests, `Workflow` is the kind of a wiki note (`NoteKind::Workflow`), not this struct. `plugins.rs` checks that the plugin's skill describes the three sections an agent writes in a CI note (`What it checks`, `When it fails`, `Run it locally`) and the rule about secrets. The hook tests in `crates/codelore/tests/hook.rs` start the binary on small projects with no workflow file. The briefing, health, pipeline and explanation tests scan fixtures with none, so they only run a scan that yields an empty list. None of these check what `parse_workflow` returns.

Left unprotected: how another crate uses a `Workflow` field it does not render, and any new field a later change adds, until a test names it.

## Gotchas

- A `Workflow` with a `problem` is the whole result for that file. Do not read its empty lists as "this workflow has no jobs".
- An alias copies a scalar to every place that uses it. A value of `env:` aliased into `name:` shows in the name.
- `working_directory` is the default of the workflow only. A job and a step have their own, each as written.
- The type is serialized into the index, so a field added to it needs a default for an index written by an older build.

## See also

- [[_index]]
- [[Actions Module]]
