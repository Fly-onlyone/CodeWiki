---
tags: [core, cl-parse]
---

# Trigger

> An event under `on:`.

## What it does

`Trigger` is one event under the `on:` key of a GitHub Actions workflow, such as a push, a pull request, a schedule or a manual start. It records the event name, the filters that narrow it (branches, tags, paths, types or a cron time), the names of the inputs of a manual or reusable workflow, and the names of the secrets a reusable workflow asks for. CodeLore uses it to write what starts each workflow in the CI notes.

## Source

- `crates/cl-parse/src/actions.rs` — definition of `Trigger`

## How it works

`workflow_of` looks for the key `on`, and falls back to the key `true`. The fallback is a leftover of YAML 1.1, which reads the bare word `on` as the boolean true. The parser, `serde-saphyr` 3, now keeps `on` as text with the options used here, so the first lookup is the one that normally hits.

`triggers_of` accepts three forms: a single event name, a list of names (each gives a plain `Trigger`) and a mapping from event to settings, which `trigger_of` reads. For `schedule`, each `cron` text is gathered into one filter named `cron`. For other events, the keys `branches`, `branches-ignore`, `tags`, `tags-ignore`, `paths`, `paths-ignore` and `types` become filters with their values as written. For `workflow_dispatch` and `workflow_call` the names under `inputs` are listed, and for `workflow_call` the names under `secrets` as well. Values of inputs and secrets are never kept.

## Items

Declared as `pub struct Trigger`.

## Used by

- [[Actions Module]] — from `trigger_of`, `triggers_of`
- [[Ci Module (render)]] — from `trigger_line`
- [[Workflow]] — from `Workflow`

## Tested by

40 tests inline in `crates/cl-parse/src/actions.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`
- and 5 more

```sh
cargo test -p cl-parse --lib actions::tests::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The parser tests in `crates/cl-parse/src/actions/tests.rs` guard the three shapes of `on:` (a string, a list, a mapping), the filters and the cron schedule, and the input and secret names of dispatch and call events. A filter key outside the seven is shown to be dropped. They also guard that no value of `with` or `secrets` is kept, and that an input's default value never reaches the output.

One test pins how the key `on` is read: the plain key, the quoted key and the key `true` all give the same event, and the parser, with its default options and with strict booleans, keeps `on` as text. If a parser upgrade went back to reading `on` as a boolean, the plain case would still pass through the `true` fallback, but this test would flag the change.

The other test files that reach this type run a scan or the binary and do not check the shape of a trigger. The hook tests start the binary on small projects with no workflow file. The plugin tests in `crates/codelore/tests/plugins.rs` read the plugin files: they check the skill's text about CI notes, not what `parse_workflow` returns. The pipeline tests of `cl-wiki` show triggers only as they appear in a rendered note.

Left unprotected: an input or secret listed under an event other than dispatch and call, and an event whose value is not a mapping, beyond the plain forms.

## Gotchas

- Only the seven filter keys are kept; anything else under an event is ignored.
- A `schedule` with no `cron` entries has no filters at all.
- The event name is kept as written, so a workflow that spells an event oddly shows it oddly.
- Filters keep their values as text and in file order, which the CI notes rely on.

## See also

- [[_index]]
- [[Actions Module]]
