---
tags: [core, cl-parse]
---

# Cmake

> `Cmake` is the result of reading every `CMakeLists.txt` in a repository.

## What it does

`Cmake` is the result of reading every `CMakeLists.txt` in a repository. It holds the targets (libraries and executables with their sources, include directories and links), the `include_directories` calls per folder, the packages the project asks for, the CTest tests, and the list of files read. Other code asks it two questions: which directories may this source file include from, and which target does this file belong to.

## Source

- `crates/cl-parse/src/cmake.rs` — definition of `Cmake`

## How it works

`read_cmake` in [[Cmake Module]] builds it. The three methods only read the finished value.

`has_targets` is true when any target exists.

`include_dirs` collects directories for one file. It takes the folder-wide `include_directories` calls whose folder contains the file. Then it takes every target that lists the file, or that sits in the file's folder or above it. It adds each target's include directories and follows its links to other targets, with a cap of 200 steps, so an executable sees the include directories of the libraries it links. The list is sorted and deduplicated.

`target_of` picks a target in three tries: one that lists the file; one that lists a file of the same name without its extension (a header next to its source); otherwise the target of the deepest folder that contains the file, with a library winning over an executable at the same depth.

## Items

Declared as `pub struct Cmake`.

Members:

- `pub fn has_targets(&self) -> bool` — true when the repository has a `CMakeLists.txt` that declares a target.
- `pub fn include_dirs(&self, file: &str) -> Vec<String>` — the directories a source file may `#include` from, besides its own: those named for the targets that list it or sit in its folder or above, for the folders it lies in, and for the targets they link.
- `pub fn target_of(&self, file: &str) -> Option<&Target>` — the target that lists `file`, else the one of the nearest folder above it, a library before an executable.

## Depends on

- [[Cmake Module]] — uses `Package`, `Target`, `Test`

## Used by

- [[Discover Module]] — from `Ctx`, `group_files`, `new`
- [[Cmake Module]] — from `Reader`, `read_cmake`
- [[CPlan]] — from `CPlan`, `cmake`
- [[Cfamily Module]] — from `declared_libraries`
- [[Testmap Module]] — from `Env`

## Tested by

5 tests in `crates/cl-parse/src/cmake/tests.rs`.

- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`
- and 1 more

```sh
cargo test -p cl-parse --lib cmake::tests::
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

No test builds a `Cmake` by hand. Its methods are reached through `read_cmake`, in the inline tests of [[Cmake Module]]:

- `include_dirs` is checked once: an executable that links a library gets that library's include directories. The folder-wide `include_directories` call is checked only as the stored `dir_includes` field, not through `include_dirs`.
- `target_of` is checked for a header beside a listed source (it pairs with that source's target), for a header deeper in a target's folder (it falls to that target), and for a file in a folder with no target, which gives `None`.
- The fields `targets`, `packages` and `tests` are checked as the data `read_cmake` fills.

Wiki tests with a `CMakeLists.txt` check results that depend on the targets. The C++ test-map tests in `crates/cl-wiki/tests/testmap/c_cpp.rs` check which test file a source change reaches through its header, and the commands built from each target. The C and C++ vault tests in `crates/cl-wiki/tests/pipeline/languages_b.rs` check the projects the targets become. One test in `crates/cl-wiki/tests/testmap/js_py.rs` checks that a CMake project gets the same test map from a scan and from the index. None calls the `Cmake` methods itself. The other listed wiki tests use no CMake file.

Left unprotected: the 200-step cap on following links, a cycle between targets, the rule that a library wins over an executable at the same depth, and the rule that a root target answers for every file. `has_targets` has no test of its own. A change to these rules would pass the inline tests.

## Gotchas

- A target with an empty folder (the repository root) counts as containing every file, so root targets add their include directories to all files.
- `target_of` can return a root target for a file that no `CMakeLists.txt` mentions, as a last resort.
- Targets from every `if` branch are present, since conditions are never evaluated, so the answers can be wider than a real build.

## See also

- [[_index]]
- [[Cmake Module]]
