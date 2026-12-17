---
tags: [core, cw-parse, module]
---

# Actions Module

> GitHub Actions workflow files read into facts: the events that start a workflow, its jobs and their steps, and the names of the secrets and environment variables it uses.

## What it does

This module reads one GitHub Actions workflow file (a YAML file under `.github/workflows`) and turns it into a [[Workflow]]: the events that start it, its jobs, the steps of each job, and the names of the secrets and environment variables it uses. The wiki's CI notes are written from these facts, so a developer can see what runs, and when, without reading YAML.

Only names are kept. The value of an `env:`, `with:` or `secrets:` entry never enters the result, so a token pasted into a workflow cannot reach a note, the index or the logs. A file that cannot be read does not stop the scan: it gives a `Workflow` that holds one `problem` sentence and nothing else.

## Source

- `crates/cw-parse/src/actions.rs` — module `cw_parse::actions`

## How it works

[[Scan Module]] calls `parse_workflow` for each workflow file. It first calls `too_large` when the file is over the size limit, so the text is not read at all.

`read` checks the size again, counting each `\r\n` as one byte so a file has one size whatever its line endings. It drops a byte order mark and refuses an empty file. Then it hands the text to the YAML parser with a budget on depth, nodes, aliases and replayed events, duplicate keys as an error, and no snippet of the source in any message. A second limit stops a file whose aliases expand to far more text than it holds. A top level that is not a mapping, or only comments, is a problem with a fixed sentence.

The parser builds a `Node` tree that keeps the order of the file. Numbers keep the text they were written with: `resolve_numbers` cuts it from the source by position, and `plausible_number` accepts it only when it agrees with the number the parser read.

`workflow_of` then reads the tree. `triggers_of` accepts `on:` as a string, a list or a mapping, and keeps only the filter keys (`branches`, `paths`, `types` and the like). A `schedule` gives one `cron` filter, and `workflow_dispatch` and `workflow_call` give the names of their inputs. `job_of` reads `needs`, `runs-on`, the matrix, a reusable workflow in `uses`, and the steps. `secrets_of` collects secret names from the job's own `secrets:` and from `secrets.X` inside `${{ }}` or an `if:` value. `job_env_of` collects the variable names of the job and its steps.

When the parser fails, `reason` gives the line and column, and `fixed_message` takes out anything the message quotes from the file.

## Items

- `pub(crate) const MAX_WORKFLOW_BYTES: usize` — A workflow file larger than this is not read. Each `\r\n` counts as one byte, so a file has one size whatever its line endings.
- [[Workflow]] — one workflow file as facts, every list in the order of the file.
- [[Trigger]] — an event under `on:`.
- [[Job]] — struct
- `pub struct Step` — public struct; used by `Job`, `job_of`, `step_lines`, `step_text`.
- `pub(crate) fn parse_workflow(text: &str) -> Workflow` — read the text of a workflow file. A text that is not a workflow gives a `Workflow` with a `problem` and nothing else.
- `const TOO_LARGE: &str` — the problem of a file over `MAX_WORKFLOW_BYTES`.
- `const EXPANDED_TOO_FAR: &str` — the problem of a file whose aliases expand to more text than it may hold.
- `pub(crate) fn too_large() -> Workflow` — the workflow of a file that is too large to read.
- `fn read(text: &str) -> Result<Workflow, String>` — private function, returns `Result<Workflow, String>`; called by `parse_workflow`.
- `fn reason(error: &serde_saphyr::Error) -> String` — the position and the parser's message, with nothing of the source.
- `fn fixed_message(message: &str) -> String` — the parser's message with what it quotes from the file taken out: a message that names a key, a tag or a value gets a fixed text, any other is cut to 200 characters.
- `fn only_comments(text: &str) -> bool` — private function, returns `bool`; called by `read`.
- `enum Node` — A YAML tree in the order of the file. Numbers keep the text they were written with.
- `fn plausible_number(raw: &str, formatted: &str) -> bool` — whether `raw`, cut from the source by a position, is a number as written and agrees with the number `formatted` that the parser read.
- `fn radix_value(raw: &str) -> Option<i128>` — the value of an integer written with a `0x`, `0o` or `0b` prefix, with an optional sign and `_` separators.
- `struct Shape` — what a node reads as before its position is known.
- `struct Key` — A mapping key: any scalar, as its text.
- `fn workflow_of(top: &Node) -> Workflow` — private function, returns `Workflow`; called by `read`.
- `struct Names` — distinct names in the order of first appearance.

And 17 more items.

## Depends on

- [[Job]] — uses `Job`
- [[Trigger]] — uses `Trigger`
- [[Workflow]] — uses `Workflow`

## Used by

- [[Scan Module]] — from `a_workflow_file_has_one_size_whatever_its_line_endings`, `a_workflow_file_over_the_limit_gets_a_problem`, `a_workflow_file_that_is_not_text_and_too_large_is_too_large_in_both_line_endings`, `read_workflows`
- [[Ci Module (render)]] — from `step_text`
- [[Workflows Module]] — from `step_lines`
- [[Job]] — from `Job`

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

The tests inline in the module hold the promise that a workflow is read into the right facts and that nothing the file holds as a value leaks out. They check each form of `on:`, the filters and schedule, the inputs and secrets of a call, `needs`, `runs-on` and matrix forms, steps, secret names found only in expressions, and working directories at the workflow, job and step level. They check that no value of `env`, `with` or `secrets` is kept, even from a file that also has names and runners.

They also hold the limits. An empty file, a file with no mapping, a broken file, a duplicate key and a file indented with tabs each give one problem sentence that quotes nothing from the source. A file over the size limit, a file of nested aliases, a deeply nested file and a job with tens of thousands of names are read quickly or refused.

The workflow tests of `cw-wiki` (`crates/cw-wiki/tests/pipeline/workflows.rs`, run with the pipeline suite) read workflows through the whole wiki run: a note appears with its triggers, jobs and links, an unreadable or empty file still gets a note that says it could not be read and quotes nothing of the file, and odd or hostile file names and contents do not fail the lint. The plugin tests only check that the writer instructions name the CI sections. The hook tests (`crates/codewiki/tests/hook.rs`), the health tests (Rust fixtures only), the note-explaining tests and the other explanation test files reach this code only through the dependency graph and never read a workflow.

Left unprotected: the exact values of the parser's budget, the cut of an unknown parser message at 200 characters, and each form of a number written in base 8 or 2.

## Gotchas

- A step that is not a mapping is dropped without a message, and a step's `env` keys count toward its job's variable names.
- `secrets.X` is found only inside `${{ }}` or as the whole value of an `if:` key. A bare `secrets.X` in a `run:` script is not.
- An alias copies a scalar wherever it is used. A file that aliases a value of `env:` into `name:` shows that value in the name, because the YAML says so.
- The key `on` is read as text, and the key `true` is read the same way, because YAML 1.1 turns `on` into a boolean.
- A matrix `include` or `exclude` is shown only as a count of entries. A `runs-on` that is an expression is kept as written.
- A working directory is kept as written, so an expression in it stays an expression.
- The problem sentences are fixed on purpose. A message that would quote a key, a tag or a value is replaced by a general one.

## See also

- [[_index]]
- [[cw-parse]]
