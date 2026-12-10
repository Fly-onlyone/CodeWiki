---
tags: [core, cw-wiki, module]
---

# Commands Module

> The commands that build, check and test a repository, read off its build files, each with what it does.

## What it does

A repository says how to build and test it in its build files: `Cargo.toml`, `package.json`, a Makefile, Gradle files and so on. This module reads those files and turns them into command lines a developer can run, each with a label that says what it does (install, build, run, test, lint). The operations note prints them, and the test map uses the test commands to tell a reader how to run the tests of a unit. The CI notes use the same labelling for the command lines of a workflow job, so a step of continuous integration is labelled with the same words as the local command and the two can be compared.

## Source

- `crates/cw-wiki/src/commands.rs` — module `cw_wiki::commands`

## How it works

`operations` collects the commands of the operations note: the Cargo ones first when the repository has a crate, then those of each other unit, each line once. For a unit that is not Rust, `unit_commands` reads its build files and entry points, using the package manager helpers for install and for running a script. `unit_tests` gives the commands that run the tests of one unit: `cargo test -p` for a crate, the test commands of `unit_commands` for anything else.

Labelling works on a line, not on a guess. `label_of_line` splits the line into words with `words_of`, which keeps a quoted part as one word. It drops leading `cd <folder> &&` steps; any other `&&`, a `;` or a pipe gives no label, because the line does more than one thing. `label_of_words` then removes what only sets the command up (`without_prefixes`: `NAME=value` words, `!`, and the wrappers `env`, `sudo`, `time`, `nohup` and `xvfb-run` with their flags). It skips flags and the values of flags that take one, steps through wrappers such as `npx`, `uv run` or a package manager's `run <script>` and `exec`, and asks `label_of` with the program and its first word. A line that only asks for `--version` or `--help` gets no label. Gradle tasks are reduced to their last part, so `:app:test` counts as a test.

## Items

- `pub(crate) enum Label` — what a command does.
- `pub(crate) struct Command` — one command line and what it does.
- `const LABELS: [(&str, Option<&str>, Label); 37]` — programs, the first word after them that is no flag, and what the command does; a word of `None` stands for any. They cover the commands `operations` prints and the commands the test map derives, but for two kinds that `label_of_line` leaves unlabelled: a test program the build made (`./build/tests/geo_tests --gtest_filter=…`) and `node --test`.
- `const VALUE_FLAGS: [(&str, &[&str]); 9]` — the flags of a program that take the next word as their value, before its first word: `npm --prefix web run build`, `mvn -f java/pom.xml package`, `gradle -p kt build`, `go build -C svc ./...`.
- `const RUNNERS: [&str; 4]` — programs that run another program's command line after a word of their own: `uv run pytest`, `poetry run python -m unittest`.
- `const MANAGERS: [&str; 4]` — the package managers, which run a script by `run <script>` and a program of the dependencies by `exec`.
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
- `fn unit_commands(repo: &Repo, unit: &Unit) -> Vec<Command>` — commands that install, run and test a unit written in another language than Rust, read off its build files and entry points.

## Depends on

- [[Pm Module]] — uses `install`, `run_script`
- [[Unit]] — uses `Unit`, `is_rust`
- [[Units]] — uses `c_tests`, `of_file`
- [[Jsbuild Module]] — uses `plain`
- [[Units Module]] — uses `is_test_file`
- [[Repo]] — uses `Repo`

## Used by

- [[Workflows Module]] — from `CommandLine`, `JobFacts`, `command_lines_from`, `targets`
- [[cw-wiki]] — from `job_lines`, `render_testing`
- [[Ci Module (render)]] — from `label_words`
- [[Test Notes Module]] — from `tested`
- [[RenderCtx]] — from `render_operations`

## Tested by

4 tests inline in `crates/cw-wiki/src/commands.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-wiki --lib commands::
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The inline tests pin down the labelling: that a program and its first word give the right label, that a whole line is labelled past flags, values of flags, wrappers and a leading `cd`, and that every command `operations` prints for a small sample repository carries the label of its own line. The wider tests in the wiki crate generate whole vaults for sample projects in several languages and check that the operations note holds the expected commands, such as the install, build and start lines of a Node project or the workspace test of a Rust one. The pipeline tests also run the labelling through the CI notes, where workflow command lines are labelled. The plugin, briefing and explanation tests reach this code only as a side effect of building a vault.

What they leave open: the table of labels is large, and only the programs the samples use are exercised. A build file shape no sample has, or a new runner or package manager, can give a wrong label or none without any test failing. The prefix wrappers and their flag tables are the least covered part.

## Gotchas

- A line with `;`, a pipe, or `&&` after something other than `cd` has no label on purpose. Do not widen this without checking the operations note.
- The tables `LABELS`, `VALUE_FLAGS`, `RUNNERS` and `MANAGERS` carry the knowledge. A flag that takes a value but is missing from `VALUE_FLAGS` makes the value count as the first word, and the label is wrong. The same holds for the flag lists of the wrappers in `without_prefixes`.
- Test programs a build made (a built `geo_tests` binary) and `node --test` are left unlabelled by `label_of_line`, though the test map derives commands for them.
- Each command line is printed once, so two units with the same line show it once.

## See also

- [[_index]]
- [[cw-wiki]]
