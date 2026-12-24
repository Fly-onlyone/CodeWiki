---
tags: [core, cl-wiki, module]
---

# Test Notes Module

> The test facts of the notes: the notes of test suites, the `Tested by` section of a module, type or crate note, and the guide to the tests.

## What it does

This module writes the facts about tests into the wiki. Three places use it: the note of a test suite, the `Tested by` section of a module, type or crate note, and the guide to the tests. It answers one question for each code note: which tests reach this code, and how do I run them? It writes only facts that rules can know. What a test checks is left to the agent's section `What the tests protect`.

## Source

- `crates/cl-wiki/src/render/test_notes.rs` — module `cl_wiki::render::test_notes`

## How it works

`tested` runs once when the render context is made. For each module and type note it takes the nearest tests from the test map, plus the note's own files that hold tests. For a crate it uses the tests of the crate's own unit: its suites, the tests inside its source files, and the unit tests in files of their own beside them. A crate with none of these reads like a module note, over all the files of its unit. The result is a map from note id to what reaches it.

`tested_by` writes the `Tested by` text from that record. A first sentence, built by `own_tests`, counts the unit tests written inline and those in separate files, and says where each stand. A module or type note names at most eight such files and counts the rest. Then come the test files, grouped under the suite that holds them (for a crate, links to its suites), and the commands in a `sh` fence. With no test within the near distance it says either that no test reaches the code at all, or that no test file reaches it within three steps.

`render_suite` lists the first files of a suite with their test names and the command for each file. `protects` links the code notes whose `Tested by` names a file of the suite, up to a cap. `render_testing` writes the Testing guide: the test commands, the counts, the files no test reaches up to a cap, and a link to every suite.

Every file path and unit name goes through `path_span`, so an odd name cannot break the text. `code` serves test names and commands: it refuses empty text, a backtick, a line break, or text that reads like a file with a line number.

## Items

- `const NO_TEST: &str` — what `Tested by` says of code no test reaches at all.
- `const NO_NEAR_TEST: &str` — what `Tested by` says of code that tests reach only from farther away than `crate::testmap::NEAR_HOPS` steps.
- `const MAX_TEST_NAMES: usize` — test names a suite note lists for one file before it counts the rest.
- `const MAX_PROTECTED: usize` — code notes a suite note links before it counts the rest.
- `const MAX_UNREACHED: usize` — files no test reaches that the guide to the tests lists.
- `const MAX_UNIT_FILES: usize` — files of unit tests a code note names before it counts the rest.
- `pub(super) enum Tested` — what tests reach the code of a note.
- `pub(super) fn tested(repo: &Repo, plan: &Plan) -> HashMap<String, Tested>` — the tests that reach each module, type and crate note of `plan`, by note id.
- `fn code(text: &str) -> Option<String>` — `text` in a code span, or `None` when a span cannot hold it as it is: it is empty, holds a backtick or a line end, or would read as a file with a line number.
- `fn own_tests(inline: (usize, &str), apart: (usize, &str)) -> Option<String>` — the sentence about the unit tests of some code: how many are written `inline`, in its own files, and how many stand `apart`, in files of their own, each with where that is. `None` without any.

## Depends on

- [[Lint Module]] — uses `is_line_ref`
- [[Commands Module]] — uses `unit_tests`
- [[Plan Module]] — uses `Plan`
- [[Rustscan Module]] — uses `is_unit_test_file`
- [[Suites Module]] — uses `unit_of_file`
- [[Testmap Module]] — uses `NearTests`
- [[Words Module]] — uses `count`
- [[Repo]] — uses `Repo`

## Used by

- [[cl-wiki]] — from `protects`, `render_suite`, `render_testing`, `tested`
- [[RenderCtx]] — from `RenderCtx`, `new`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The pipeline tests run whole syncs on sample repositories and read the notes. They hold the exact `Tested by` text of a module and a crate, the sentence that counts inline tests and tests in separate files, the two fixed sentences for no test, and the three-step limit between near and far tests. They hold the text of suite notes, their `Protects` links, the `Run:` command for each Python test, the cap on listed files, and the exact counts and unreached files of the Testing guide.

A sync adds a suite note for a folder, a large file or tests beside the code. It keeps an explained suite note when its test file is split into module files. An explained note that the plan drops waits in a retire proposal. Odd file names leave the lint clean, and line ends change nothing.

They also hold that a change to a listed test file marks an explanation as behind, that a newly listed file does the same to a written tests section, that an explanation without that section only waits as incomplete, and that the section goes when no test names the code.

Left unprotected: the cap on test names for one file, and the caps on protected notes, on unreached files and on unit-test files named for one note.

## Gotchas

- The two sentences for no tests are fixed texts that other code and tests compare against. Change one and the checks that look for them fail.
- Near means a few steps through the dependency graph. A near test says nothing about how well it checks the code.
- A line with a file name and a number would be refused by the note lint, which is why `code` refuses such text and `path_span` guards every path.
- Lists are cut at fixed caps (40 test names, 20 protected notes, 20 unreached files, 8 files of unit tests), and the rest is counted.
- A crate with no suite and no unit test of its own reads like a module note, over the files of its unit, so its `Tested by` can name tests of other units.

## See also

- [[_index]]
- [[cl-wiki]]
