---
tags: [core, cl-wiki, module]
---

# Ci Module (render)

> The notes of continuous integration: one for each GitHub Actions workflow file, and the guide from push to release.

## What it does

This module writes the notes about continuous integration: one note for each GitHub Actions workflow file, and the guide `From Push to Release` that shows how events reach workflows. It turns the facts of [[Workflows Module]] into Markdown for the vault.

A workflow file is text that anyone who can open a pull request may change, and the notes are Markdown. So every name, pattern or command taken from a file is wrapped in a code span or cleaned into a diagram label. This keeps a hostile file name or command from becoming a link, a heading, a tag or the end of a code block.

## Source

- `crates/cl-wiki/src/render/ci.rs` — module `cl_wiki::render::ci`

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

- [[cl-wiki]] — from `job_lines`, `jobs`, `render_push_to_release`, `render_workflow`

## Tested by

2 tests inline in `crates/cl-wiki/src/render/ci.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --lib render::ci::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline tests hold the safety promises of the module: a list stops at the name cap and counts the rest, and invisible and direction-changing characters become spaces in a code span and in a diagram label, with a long text cut to the span's limit.

The pipeline tests run real workflow files through the wiki and check the note text. They hold the exact text of a normal workflow note, with its triggers, its diagram of `needs`, its job and step bullets and its links. A file that cannot be read still gets a note that does not repeat its content. Hostile names do not break the lint. Thousands of names, very long values, many jobs and many steps give short notes. The guide joins events that start the same workflows, keeps events with different sets apart, counts what it leaves out, and names Dependabot and unused local actions. A script links to its own note, else to the note of its folder or unit.

The health, agent-docs, decisions, move, suite and JavaScript and Python tests only meet the module through a whole run, on fixtures that assert nothing about workflow notes.

Left unprotected: which note a target links to when both a suite and a folder note cover it, and the bullet of a job with more targets than the list holds.

## Gotchas

- The diagram of the guide is limited by the job cap. Events and workflows that do not fit are named in a sentence under it, not drawn.
- Events with the same set of drawn workflows share one node, so the diagram can show fewer event nodes than the files name events.
- A list stops at the name cap. The rest is only counted.
- `node_label` replaces quotes, brackets, `|`, `;`, `#`, `%`, `&` and a backslash with spaces. A label empty after cleaning becomes `job N`, `event N` or `workflow N`.
- A step with no name and no `uses:` is shown by its first command, cut short. A step with neither is `an unnamed step`.
- A code span from a file holds at most 120 characters, a step description at most 80.
- A target a job points at links to the most specific note that covers it: the file's own note, a suite, its folder, its unit. A called workflow links only when it has a note.

## See also

- [[_index]]
- [[cl-wiki]]
