---
tags: [core, cw-parse]
---

# Trigger

> An event under `on:`.

## What it does

`Trigger` is one event under the `on:` key of a GitHub Actions workflow, such as a push, a pull request, a schedule or a manual start. It records the event name, the filters that narrow it (branches, tags, paths, types or a cron time), the names of the inputs of a manual or reusable workflow, and the names of the secrets a reusable workflow asks for. CodeWiki uses it to write what starts each workflow in the CI notes.

## Source

- `crates/cw-parse/src/actions.rs` — definition of `Trigger`

## How it works

`workflow_of` finds `on`, and also `true`, because YAML 1.1 reads the key `on` as the boolean true. `triggers_of` accepts three forms: a single event name, a list of names (each gives a plain `Trigger`) and a mapping from event to settings, which `trigger_of` reads. For `schedule`, each `cron` text is gathered into one filter named `cron`. For other events, the keys `branches`, `branches-ignore`, `tags`, `tags-ignore`, `paths`, `paths-ignore` and `types` become filters with their values as written. For `workflow_dispatch` and `workflow_call` the names under `inputs` are listed, and for `workflow_call` the names under `secrets` as well. Values of inputs and secrets are never kept.

## Items

Declared as `pub struct Trigger`.

## Used by

- [[Actions Module]] — from `trigger_of`, `triggers_of`
- [[Ci Module (render)]] — from `trigger_line`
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

The parser tests in `crates/cw-parse/src/actions/tests.rs` guard the three shapes of `on:` (a string, a list, a mapping), the quirk that the key reads as `true`, the filters and the cron schedule, and the input and secret names of dispatch and call events. They also guard that no value of `with` or `secrets` is kept.

The other test files that reach this type, such as the briefing, hook and pipeline tests, run the code that uses it but do not check its shape. A filter on an event not in the list of filter keys is silently left out, and no test says that this is wanted.

## Gotchas

- Only the seven filter keys are kept; anything else under an event is ignored.
- A `schedule` with no `cron` entries has no filters at all.
- The event name is kept as written, so a workflow that spells an event oddly shows it oddly.
- Filters keep their values as text and in file order, which the CI notes rely on.

## See also

- [[_index]]
- [[Actions Module]]
