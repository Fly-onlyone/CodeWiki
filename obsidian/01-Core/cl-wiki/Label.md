---
tags: [core, cl-wiki]
---

# Label

> What a command does.

## What it does

`Label` says what a command does: build, test, lint, format or package. The wiki uses it to tell a developer which command to run for which purpose, in operations notes, workflow notes and the test map. A command that installs dependencies or runs the program has no label.

## Source

- `crates/cl-wiki/src/commands.rs` — definition of `Label`

## How it works

Labels are decided in `commands.rs`. A table maps a program and its first word to a label, such as `cargo test` to `Label::Test`, `npm run lint` to `Label::Lint` or `mvn package` to `Label::Package`. `label_of` looks up one program and word. `label_of_line` handles a whole command line: it allows `cd` steps before the real command and skips flags that take a value, and returns `None` for any other chaining. The commands the wiki prints for each kind of project are built with their label set. `Label::word` gives the lowercase word a note uses.

## Items

Declared as `pub(crate) enum Label`.

Members:

- `pub(crate) fn word(self) -> &'static str` — the word a note uses for the label.

## Used by

- [[Commands Module]] — from `Command`, `LABELS`, `label_of`, `label_of_line`
- [[Workflows Module]] — from `CommandLine`, `JobFacts`
- [[cl-wiki]] — from `job_lines`
- [[Ci Module (render)]] — from `label_words`

## Tested by

4 tests inline in `crates/cl-wiki/src/commands.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/opening.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`
- and 4 more

```sh
cargo test -p cl-wiki --lib commands::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline tests of the commands module check that a command is labelled by its program and first word, that lines with flags, wrappers or a leading `cd` are labelled right, that queries and skipped or build-only Gradle tasks get no label, and that each command printed for sample repositories has the label of its own line, with every kind of label seen.

The pipeline tests in `crates/cl-wiki/tests/pipeline/js_python_units.rs` check the command lines of the operations note for React, pnpm, yarn, bun and Python projects. They compare the printed text, so they hold the order and wording of the commands, not their labels.

The other test files, the briefing, explanation, move and retire tests among them, build a vault on fixture projects, so they reach labels only as a side effect and assert nothing about them. A label wrongly set for a rare program is not likely to be caught.

## Gotchas

- A line that chains steps with `&&` after something other than `cd`, or uses `;` or a pipe, has no label, since it does more than one thing.
- Test programs built by the build itself and `node --test` are deliberately unlabelled.
- The label table has a fixed size, so adding a program means changing its length too.

## See also

- [[_index]]
- [[Commands Module]]
