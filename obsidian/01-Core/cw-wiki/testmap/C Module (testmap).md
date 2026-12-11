---
tags: [core, cw-wiki, module]
---

# C Module (testmap)

> C and C++ tests: the test macros the parser recorded (`TEST`, `TEST_CASE`, `BOOST_AUTO_TEST_CASE`) and what CMake registers with CTest, run by the test executable or by `ctest`.

## Source

- `crates/cw-wiki/src/testmap/c.rs` — module `cw_wiki::testmap::c`

## How it works

1. `gather` in [[Testmap Module]] calls `add_c_pair_dependents`. `add_c_pair_dependents` calls `c_module_map` in [[Cfamily Module]].
2. `CTests::command` and `CTests::ctest_alternative` in [[CTests]] call `regex_escape`.
3. `CTests::commands` in [[CTests]] calls `split_c_command`.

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

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## See also

- [[_index]]
- [[cw-wiki]]
