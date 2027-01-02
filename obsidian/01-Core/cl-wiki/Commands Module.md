---
tags: [core, cl-wiki, module]
---

# Commands Module

> The commands that build, check and test a repository, read off its build files, each with what it does.

## What it does

A repository says how to build and test it in its build files: `Cargo.toml`, `package.json`, a Makefile, Gradle files and so on. This module reads those files and turns them into command lines a developer can run, each with a label that says what it does (install, build, run, test, lint). The operations note prints them, and the test map uses the test commands to tell a reader how to run the tests of a unit. The CI notes use the same labelling for the command lines of a workflow job, so a step of continuous integration is labelled with the same words as the local command and the two can be compared.

## Source

- `crates/cl-wiki/src/commands.rs` — module `cl_wiki::commands`

## How it works

`operations` collects the commands of the operations note: the Cargo ones first when the repository has a crate, then those of each other unit, each line once. For a unit that is not Rust, `unit_commands` reads its build files and entry points, using the package manager helpers for install and for running a script. `unit_tests` gives the commands that run the tests of one unit: `cargo test -p` for a crate, the test commands of `unit_commands` for anything else.

For Python, `python_tests` picks the runner the test map found. It prints `python -m pytest` when the map has no Python test file, or when any of the unit's tests needs something other than unittest. Otherwise it prints `python -m unittest discover`. Discovery enters packages only, so the line starts at the nearest folder above each test file that has no `__init__.py`, and adds a pattern for a file whose name does not start with `test`.

Labelling works on a line, not on a guess. `label_of_line` splits the line into words with `words_of`, which keeps a quoted part as one word. It drops leading `cd <folder> &&` steps; any other `&&`, a `;` or a pipe gives no label, because the line does more than one thing. `label_of_words` then removes what only sets the command up (`without_prefixes`: `NAME=value` words, `!`, and wrappers such as `env`, `sudo` and `time` with their flags). It skips flags and the values of flags that take one, steps through `npx`, `uv run` or a package manager's `run <script>` and `exec`, and asks `label_of` with the program and its first word. A line that only asks for `--version` or `--help` gets no label. Gradle tasks are reduced to their last part, so `:app:test` counts as a test.

## Items

- [[Label]] — what a command does.
- `pub(crate) struct Command` — one command line and what it does.
- `pub(crate) fn label_of(program: &str, first_word: &str) -> Option<Label>` — what a command does, told by its program and the first word after it that is no flag (`cargo test --workspace` is `cargo`, `test`); for a package manager's `run`, the word is the script's name (`npm run build` is `npm`, `build`). `None` for a command `LABELS` does not hold, and for one that installs or runs.
- `pub(crate) fn label_of_line(line: &str) -> Option<Label>` — what a whole command line does, as `label_of` tells it once the line is taken apart: flags and the values of the flags in `VALUE_FLAGS` are skipped, a package manager's `run <script>` is the script, `exec`, `npx`, `bunx` and the runners of `RUNNERS` give way to the program they run, and leading `cd <folder> &&` steps are dropped. A Gradle task is its last part (`:app:test` is `test`), and the test tasks of a source set (`jvmTest`, `allTests`) are `test`. Any other chaining (`&&` after a step that is no `cd`, `;`, `|`) gives `None`: such a line does more than one thing.
- `pub(crate) fn words_of(line: &str) -> Vec<String>` — the words of a command line, a quoted part one word without its quotes.
- `fn first_word(program: &str, words: &[String]) -> Option<usize>` — where the first word of `words` that is no flag is, skipping the values of `program`'s flags in `VALUE_FLAGS`.
- `fn label_of_words(words: &[String]) -> Option<Label>` — private function, returns `Option<Label>`; called by `label_of_line`.
- `fn is_test_task(task: &str) -> bool` — whether a Gradle task runs tests: it ends in `Test` (`jvmTest`, `connectedAndroidTest`, `integrationTest`) or is `test` followed by a capital (`testDebugUnitTest`), unless it only builds, packages or publishes what the tests use.
- `pub(crate) fn without_prefixes(words: &[String]) -> &[String]` — the words of a command without what only sets it up: `NAME=value` words, `!`, and the wrappers `env`, `sudo`, `time`, `nohup` and `xvfb-run` with their flags. What the label of a line and the unit it points at are read from.
- `fn is_assignment(word: &str) -> bool` — `NAME=value`.
- `pub(crate) fn operations(repo: &Repo, sources: &[String]) -> Vec<Command>` — the commands of the operations note, in its order: Cargo's when the repository has a crate, then each other unit's, each line once. `sources` are the note's source files.
- `pub(crate) fn unit_tests(repo: &Repo, unit: &Unit) -> Vec<String>` — the commands that run the tests of one unit: `cargo test -p` for a crate, the test commands of `unit_commands` for any other unit.
- `fn rust_commands(sources: &[String]) -> Vec<Command>` — Cargo's commands for the workspace, and `cargo deny` when the note's sources hold its `deny.toml`.
- `fn unit_commands(repo: &Repo, unit: &Unit) -> Vec<Command>` — commands that install, run and test a unit written in another language than Rust, read off its build files and entry points.
- `fn python_commands(repo: &Repo, unit: &Unit) -> Vec<Command>` — pip installs, the program's first entry point, and what runs the tests when the repository has Python tests.
- `fn js_commands(unit: &Unit) -> Vec<Command>` — the package manager's install, then its `build`, `test`, `lint` and `start` scripts that the package has.
- `fn dotnet_commands(repo: &Repo, unit: &Unit) -> Vec<Command>` — `dotnet build` and `dotnet test` of the solution above the project, or of the project without one, and `dotnet run` of a project with an entry point.
- `fn go_commands(repo: &Repo, unit: &Unit) -> Vec<Command>` — `go build`, `go test` when the module has tests, and `go run` of each entry point, all from the repository root.
- `fn c_commands(repo: &Repo, unit: &Unit) -> Vec<Command>` — CMake's configure and build, and CTest when CMake registers tests.
- `fn java_commands(repo: &Repo, unit: &Unit) -> Vec<Command>` — Maven's `package` for each `pom.xml`, Gradle's `build` (through the wrapper when there is one) for each other build file.

And 8 more items.

## Depends on

- [[Pm Module]] — uses `install`, `run_script`
- [[Unit]] — uses `Unit`, `is_rust`
- [[Units]] — uses `c_tests`, `of_file`
- [[Jsbuild Module]] — uses `plain`
- [[Suites Module]] — uses `unit_of_file`
- [[Testmap Module]] — uses `TestFile`
- [[Detect Module]] — uses `is_test_file`
- [[Language]] — uses `from_path`

## Used by

- [[Workflows Module]] — from `command_lines_from`, `targets`, `unit_keys`
- [[cl-wiki]] — from `render_operations`, `render_testing`
- [[Test Notes Module]] — from `tested`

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

The inline tests pin down the labelling: a program and its first word give the right label, a whole line is labelled past flags, values of flags, wrappers and a leading `cd`, and a query (`--version`, `--help`), a skipped Gradle task or a task that only ends in `Test` is no run. They also write sample repositories in two layouts and check that every command `operations` prints carries the label of its own line, and that every label (and none) is seen.

The pipeline tests generate whole vaults for sample projects. The ones in `crates/cl-wiki/tests/pipeline/testing_notes.rs` pin the whole text of the operations note, for a repository with many kinds of build file and for a small Cargo workspace, so a change to the order or wording of a command fails them. The ones in `crates/cl-wiki/tests/pipeline/js_python_units.rs` check the install, build and test lines of React, pnpm, yarn and bun projects. They also check that every note names the same Python test runner: pytest for bare test functions, and unittest discovery, from the right folder and with the right pattern, for `TestCase` classes alone.

The tests of moves, removals and retiring notes, the other pipeline and explanation tests and the briefing tests reach this code only as a side effect of building a vault. They check nothing about labels or commands.

Left open: only the programs the samples use are exercised. A new runner or package manager can give a wrong label or none without any test failing.

## Gotchas

- A line with `;`, a pipe, or `&&` after something other than `cd` has no label on purpose. Do not widen this without checking the operations note.
- The tables `LABELS`, `VALUE_FLAGS`, `RUNNERS` and `MANAGERS` carry the knowledge. A flag that takes a value but is missing from `VALUE_FLAGS` makes the value count as the first word, and the label is wrong. The same holds for the flag lists of the wrappers in `without_prefixes`.
- Test programs a build made (a built `geo_tests` binary) and `node --test` are left unlabelled by `label_of_line`, though the test map derives commands for them.
- Each command line is printed once, so two units with the same line show it once.

## See also

- [[_index]]
- [[cl-wiki]]
