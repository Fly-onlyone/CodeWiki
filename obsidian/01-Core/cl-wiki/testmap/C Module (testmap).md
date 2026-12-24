---
tags: [core, cl-wiki, module]
---

# C Module (testmap)

> C and C++ tests: the test macros the parser recorded (`TEST`, `TEST_CASE`, `BOOST_AUTO_TEST_CASE`) and what CMake registers with CTest, run by the test executable or by `ctest`.

## What it does

The test map answers: after a change, which tests should I run, and with which command? This module is the C and C++ part. It reads the tests the parser found (macros of GoogleTest, Catch2, Boost.Test, doctest) and what CMake registers with CTest. It builds the run command for a test file, and it merges the commands of many files into as few runs as possible. It also makes a change to a C source reach the tests that include its header.

## Source

- `crates/cl-wiki/src/testmap/c.rs` — module `cl_wiki::testmap::c`

## How it works

`add_c_pair_dependents` groups files into modules with `c_module_map`: a header and its source of the same name are one module. Every file of such a module then gets the dependents of all the others, so a test that reaches the header also reaches the source.

`CTests` (see [[CTests]]) writes one command per test file. `commands` first calls `split_c_command` to take each command apart: the base that runs (`ctest --test-dir build` or a test executable), the filter kind (`CFilter`), and the chosen names. Commands with the same base are merged. A name from a file with no filter makes the whole run unfiltered. When the merged names pass `MAX_C_TESTS`, the base alone runs, because a long list would cost more than it saves. `regex_escape` makes CTest regexes literal. `Registration` says whether CMake discovers tests by name, registers a plain executable, or does neither.

## Items

- `add_c_pair_dependents` — A test that reaches what a header declares reaches the source that defines it, so a change to the source impacts it too. The header and the source of one name are one module; every file of a module gets the files that depend on any other file of it.
- `const MAX_C_TESTS: usize` — more tests than this in one run and the run is the whole executable, or every test CTest knows: a list of names would be longer than the run it saves.
- `enum CFilter` — the test frameworks of C and C++ code that the parser reads.
- `enum Registration` — how CMake registers the tests of an executable with CTest.
- `fn regex_escape(text: &str) -> String` — `text` as a regular expression that matches it and nothing else.
- [[CTests]] — struct
- `fn split_c_command(command: &str) -> (String, Option<CFilter>, Vec<String>)` — the parts of a command `CTests::command` wrote: what runs, how the tests are chosen, and the names chosen.

## Depends on

- [[Cfamily Module]] — uses `c_module_map`

## Used by

- [[CTests]] — from `command`, `commands`, `ctest_alternative`, `registration`
- [[Testmap Module]] — from `gather`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The C and C++ tests of the map build a CMake fixture and hold these promises of this module. A C++ test file is mapped to the command that runs it: a regex run through `ctest` for tests CTest knows by name, a test executable with its framework's filter for the rest, and no command when no build file exists. A change to a source reaches the tests that include its header. Several `ctest` regexes fold into one run while each executable keeps its own. Past the limit of names in one run, the whole `ctest` or the whole executable runs.

The shared tests of the map hold the nearest-test rules that every language uses, such as the step limit and the cap on named files. They also check that the map built from a scan equals the map built from the index, on the C++ fixture too.

The tests of unit tests in their own files and of build scripts use Rust fixtures only, so they say nothing of C.

Not pinned down: the doctest filter, and `split_c_command` on unusual names such as a quote or bracket in a Catch title. A comma in a title is checked only in the name the scan reads, not in a command.

## Gotchas

- `split_c_command` parses text that `CTests::command` wrote. If the command format changes in one place, the other must follow.
- The folder `build` is assumed. It is where `cmake -S . -B build` puts a build.
- More than eight names in one run means the whole executable or the whole CTest run.

## See also

- [[_index]]
- [[cl-wiki]]
