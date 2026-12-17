---
tags: [core, cw-wiki, module]
---

# Test Notes Module

> The test facts of the notes: the notes of test suites, the `Tested by` section of a module, type or crate note, and the guide to the tests.

## What it does

This module writes the facts about tests into the wiki. Three places use it: the note of a test suite, the `Tested by` section of a module, type or crate note, and the guide to the tests. It answers one question for each code note: which tests reach this code, and how do I run them? It writes only facts that rules can know. What a test checks is left to the agent's section `What the tests protect`.

## Source

- `crates/cw-wiki/src/render/test_notes.rs` — module `cw_wiki::render::test_notes`

## How it works

`tested` runs once when the render context is made. For each module and type note it takes the nearest test files from the test map, plus the files with inline tests. For a crate it uses the tests of the crate's own unit: suite notes and inline tests, with the commands from the commands module (`cargo test -p` for a crate). A crate with no test of its own reads like a module note, over all the files of its unit. The result is a map from note id to what reaches it.

`tested_by` writes the `Tested by` text from that record. With tests it lists them (files grouped under the suite that holds them, or suite links for a crate) and gives the commands in a `sh` fence. With none within the near distance it says either that no test reaches the code at all, or that no test file reaches it within three steps, when a test reaches it only from farther away.

`render_suite` lists the first files of a suite with their test names and the command that runs each file. `protects` links the code notes whose `Tested by` names a file of the suite, up to a cap, and counts the rest. `render_testing` writes the Testing guide: the test commands of the operations note, the counts, and the files no test reaches up to a cap, with a link to every suite.

Every file path and unit name that goes into a note passes through `path_span`, so an odd name cannot break the text. `code` serves test names and commands: it refuses empty text, a backtick, a line break, or text that reads like a file with a line number.

## Items

- `const NO_TEST: &str` — what `Tested by` says of code no test reaches at all.
- `const NO_NEAR_TEST: &str` — what `Tested by` says of code that tests reach only from farther away than `crate::testmap::NEAR_HOPS` steps.
- `const MAX_TEST_NAMES: usize` — test names a suite note lists for one file before it counts the rest.
- `const MAX_PROTECTED: usize` — code notes a suite note links before it counts the rest.
- `const MAX_UNREACHED: usize` — files no test reaches that the guide to the tests lists.
- `pub(super) enum Tested` — what tests reach the code of a note.
- `pub(super) fn tested(repo: &Repo, plan: &Plan) -> HashMap<String, Tested>` — the tests that reach each module, type and crate note of `plan`, by note id.
- `fn code(text: &str) -> Option<String>` — `text` in a code span, or `None` when a span cannot hold it as it is: it is empty, holds a backtick or a line end, or would read as a file with a line number.

## Depends on

- [[Lint Module]] — uses `is_line_ref`
- [[Commands Module]] — uses `unit_tests`
- [[Plan Module]] — uses `Plan`
- [[Suites Module]] — uses `unit_of_file`
- [[Testmap Module]] — uses `NearTests`
- [[Repo]] — uses `Repo`

## Used by

- [[cw-wiki]] — from `protects`, `render_suite`, `render_testing`, `tested`
- [[RenderCtx]] — from `RenderCtx`, `new`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests of the crate run whole syncs on sample repositories and read the generated notes. They hold in place that a code note with tests carries a `Tested by` section with the right suite links and commands, that code no test reaches says so in the exact words, that a crate with no tests of its own says how near the tests of others are, that suite notes list at most the cap of files and say how many more, that the guide to the tests tells how to run them and what they miss, and that odd names in test files and folders leave the vault lint clean. The explanation tests also hold that the agents' queue notices a note that lacks the section about tests, and that a note whose tests changed waits as behind.

The health test generates a wiki for a small fixture whose only tests are inline, and reads only the unit note and the drift report. It does not check a `Tested by` section, so it adds no protection here.

What they leave open: the caps on listed test names and protected notes are checked only where a sample is large enough to reach them, and the line between near and far tests is checked on a few shapes of dependency.

## Gotchas

- The two sentences for no tests are fixed texts that other code and tests compare against. Change one and the checks that look for it fail.
- Near means a small number of steps through the dependency graph. A test that is near says nothing about how well it checks the code.
- A line with a file name and a number would be refused by the note lint, which is why `code` refuses such text.
- Lists are cut at fixed caps, and the rest is counted, so a note never shows every name.

## See also

- [[_index]]
- [[cw-wiki]]
