---
tags: [core, cw-wiki, module]
---

# Ci Module (render)

> The notes of continuous integration: one for each GitHub Actions workflow file, and the guide from push to release.

## What it does

This module writes the notes about continuous integration: one note for each GitHub Actions workflow file, and the guide `From Push to Release` that shows how events reach workflows. It turns the facts of [[Workflows Module]] into Markdown for the vault.

A workflow file is text that anyone who can open a pull request may change, and the notes are Markdown. So every name, pattern or command taken from a file is wrapped in a code span or cleaned into a diagram label. This keeps a hostile file name or command from becoming a link, a heading, a tag or the end of a code block.

## Source

- `crates/cw-wiki/src/render/ci.rs` — module `cw_wiki::render::ci`

## How it works

`render_workflow` writes one workflow note. `Source` lists the file and the local actions it uses. When the file could not be read, `Jobs` holds one sentence from `sentence`, which strips characters Markdown would act on. Otherwise `triggers` writes a bullet for each event with its filters, inputs and secret names, and `jobs` writes the jobs.

`jobs` draws a Mermaid diagram of the `needs` between jobs when any job has a `needs`, and then a bullet for each job from `job_lines`. A job bullet says where it runs, what it needs, its matrix, a reusable workflow it calls (a link when that workflow has a note), the labels of its steps, the units and files its commands point at, and secret and variable names. Each step is named by `step_text`: its name, else the action it uses, else its first command. A step shows the labels of its commands, such as test or lint.

`render_push_to_release` draws events on the left and workflows on the right, with an arrow from an event to each workflow it starts and from a workflow to each workflow it calls. Events that start exactly the same drawn workflows are joined into one node, named by those events in the order they first appear, and a workflow gets one arrow from such a node. Events whose sets differ keep nodes of their own. The diagram stays within the job cap, so a large repository gets a note that says how many events and workflows it leaves out.

Every list goes through `list_and` or `list_with`, which stop at the name cap and say `and N more`. `quoted` and `cut` limit the length of each text.

## Items

- `const MAX_STEP_CHARS: usize` — characters a step description keeps before it is cut.
- `const MAX_QUOTED_CHARS: usize` — characters a code span of a text from a workflow file keeps.
- `const MAX_LABEL_CHARS: usize` — characters a diagram label keeps.
- `fn quoted(text: &str) -> String` — A text the workflow file holds, in a code span of at most `MAX_QUOTED_CHARS` characters.
- `fn cut(text: &str, limit: usize) -> String` — `text` cut to `limit` characters, with an ellipsis when it was cut.
- `fn node_label(text: &str, fallback: &str) -> String` — A label of a diagram node: nothing in it ends the quoted label, the line or the block.
- `fn sentence(text: &str) -> String` — A sentence of the parser's, as one plain line that ends in a full stop.
- `fn list_and<T>(items: &[T], shape: impl Fn(&T) -> String) -> String` — the first `MAX_NAMES_LISTED` of `items` as one line, each shaped by `shape`: `a, b, and c` when all of them fit, else the listed ones with `and N more` after them.
- `fn list_with<T>(items: &[T], shape: impl Fn(&T) -> String, sep: &str) -> String` — the first `MAX_NAMES_LISTED` of `items` joined with `sep`, and `and N more` after them when there are more.
- `fn label_words(labels: &[Label]) -> Vec<&'static str>` — the names of the labels of a list of steps, once each.
- `fn trigger_line(trigger: &Trigger) -> String` — the bullet of one event of the `on:` of a workflow.
- `fn step_text(step: &Step) -> String` — what a step is called in a note: its name, else the action it uses, else its first command.

## Depends on

- [[Words Module]] — uses `join_and`, `one_line`, `span`
- [[Workflows Module]] — uses `MAX_NAMES_LISTED`, `is_invisible`, `step_lines`
- [[Label]] — uses `Label`, `word`
- [[Actions Module]] — uses `Step`
- [[Trigger]] — uses `Trigger`

## Used by

- [[cw-wiki]] — from `job_lines`, `jobs`, `render_push_to_release`, `render_workflow`

## Tested by

2 tests inline in `crates/cw-wiki/src/render/ci.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --lib render::ci::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests inline in the module hold the two safety promises of the file: a list stops at the name cap and counts the rest, and invisible and direction-changing characters become spaces in a code span and in a diagram label, with a long text cut to the span's limit.

The pipeline tests carry the rest. They run real workflow files through the wiki and check the note text: triggers, jobs and links, an unreadable file that still gets a note, hostile names that do not break the lint, a workflow with thousands of names, many workflows in the guide, and a diagram that leaves out what does not fit. They also check that events which start the same workflows are one node of the guide, while events with different sets keep their own.

The health test builds its wiki from a fixture with no workflow files, so it never reaches this module's output. The agent-docs, decisions and explanation tests only meet the module through the wiki's whole run, and the other pipeline files (explained notes, moved notes, suites, JavaScript and Python units) run it as part of a full sync without checking its text.

Left unprotected: the exact wording of a job bullet when several facts combine, and the choice of the note a target links to when a file has several candidates.

## Gotchas

- The diagram of the guide is limited by the job cap. Events and workflows that do not fit are named in a sentence under it, not drawn.
- Events with the same set of drawn workflows share one node, so a diagram can show fewer event nodes than the workflow files name events. The node's label lists the events it stands for.
- A list stops at the name cap. The rest is only counted.
- `node_label` replaces quotes, brackets, `|`, `;`, `#`, `%`, `&` and a backslash with spaces. A label that is empty after cleaning becomes `job N`, `event N` or `workflow N`.
- A step with no name and no `uses:` is shown by its first command, cut short. A step with neither is `an unnamed step`.
- A code span from a file holds at most 120 characters, and a step description at most 80.
- A workflow that calls another one links to its note only when that file is in the repository and has a note.

## See also

- [[_index]]
- [[cw-wiki]]
