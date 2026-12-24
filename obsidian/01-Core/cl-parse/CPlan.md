---
tags: [core, cl-parse]
---

# CPlan

> What the scan knows about the C and C++ files of one repository.

## What it does

`CPlan` holds what the scan decides about all C and C++ files of a repository before it parses them. A parser sees one file. This plan sees every path, so it can answer questions no single file can: is this `.h` C or C++, which module does a file belong to, which files are vendored, and what does `#include "x/y.h"` point at (a file in the repository, a declared library, or the platform). The plan only decides about files and includes. The later reach of includes between modules, used when a definition is merged with a declaration, is in [[Cfamily Module]].

## Source

- `crates/cl-parse/src/cfamily.rs` — definition of `CPlan`

## How it works

`CPlan::build` runs once per scan and returns `None` when there is no C or C++ file.

1. It collects headers and sources. Files under vendored folders such as `third_party` or `vendor` are marked vendored and are not parsed, but only when the repository has code outside them.
2. It decides the language of each file. A `.h` is C++ if `looks_cpp` finds C++-only words outside `#ifdef __cplusplus` blocks. If not, the source of the same name decides, then the folder's sources (C++ only means C++), else C.
3. It names modules with `module_names`, pairing a header with its source of the same stem, even across folders when each is unique.
4. It reads CMake files and package files (`vcpkg.json`, `conanfile.txt`, `conanfile.py`, `conan.lock`) to learn which libraries the repository declares.

Later, `include_dirs` gives the directories an include may be relative to (CMake include directories plus `include`, `src`, `lib` at each level up). `include` then tries a quoted include next to the file, then those directories, then a name only one file can mean. A hit in a vendored tree becomes a library named by its folder. No hit falls to `library`, which says platform headers are unknown and matches the first path part against declared libraries.

## Items

Declared as `pub struct CPlan`.

Members:

- `pub fn build(paths: &[String], read: &dyn Fn(&str) -> Option<String>) -> Option<Self>` — `None` when the repository has no C or C++ file.
- `pub fn include_dirs(&self, file: &str) -> HashSet<String>` — directories an include of `file` may be written relative to, besides its own folder.
- `pub fn cmake(&self) -> &Cmake` — public method, returns `&Cmake`.
- `pub fn include(&self, from: &str, dirs: &HashSet<String>, spec: &str, quoted: bool) -> Include` — what `#include` `spec` means in `from`, given the directories `Self::include_dirs` named for it.
- `fn library(&self, spec: &str) -> Include` — A library the repository declares and `spec` is evidently from.

And 1 more private item with no comment.

## Depends on

- [[Cfamily Module]] — uses `PLATFORM_DIRS`, `PLATFORM_HEADERS`, `declared_libraries`, `dir_of`
- [[Language]] — uses `Language`, `from_path`
- [[C Module]] — uses `Include`
- [[Cdeps Module]] — uses `names_library`
- [[Cmake Module]] — uses `read_cmake`
- [[Cmake]] — uses `Cmake`

## Used by

- [[Cfamily Module]] — from `fold_declared_elsewhere`, `home_of`, `includes_of`, `looks_cpp`
- [[Scan Module]] — from `Scan`, `read`

## Tested by

7 tests in `crates/cl-parse/src/cfamily/tests.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`

```sh
cargo test -p cl-parse --lib cfamily::tests::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The inline tests (in `crates/cl-parse/src/cfamily/tests.rs`) build a `CPlan` from a list of paths and file texts, with no disk, and check what the plan decides:

- `looks_cpp` calls a header C++ when it holds C++-only words (class, namespace, template, `std::`, an `#include` of a name with no extension), and not when those words sit in comments, strings, a name such as `class_id`, or a `__cplusplus` guard. The same words outside the guard count again.
- A `.h` gets its language in the order the plan promises: its own text, then the source of the same name, then the folder's sources, else C. A `.hpp` is C++.
- A header and its source of one stem become one module, also across folders when each name is unique. Two same-named sources with no header stay separate modules.
- `include` resolves to a repository file (next to the file, or through a CMake include directory), a library the build files declare (CMake `find_package`, vcpkg), a vendored library named by its folder, or `Include::Unknown`. Platform headers and unknown names are never guessed.
- A repository of only vendored code is still parsed.

Wiki tests reach the plan through C and C++ projects. The vault tests in `crates/cl-wiki/tests/pipeline/languages_b.rs` show modules, units and build files in the written notes. One test in `crates/cl-wiki/tests/testmap/js_py.rs` checks that a C++ project gets the same test map from a scan and from the index. Neither checks the plan's choices one by one. The other listed wiki tests use fixtures in other languages and touch the plan only through the dependency graph.

Left unprotected: the Conan files are not exercised here, and neither is the order of `include_dirs` across several nested levels. A header whose name two folders share, in different languages, has no test.

## Gotchas

- A repository made only of vendored code is parsed normally. The vendored rule applies only if there is own code.
- An include that matches nothing, or a library the repository never declared, is `Include::Unknown`. It is not guessed.
- Platform headers (`stdio.h`, `sys/types.h`, `windows.h`) and extensionless names (`vector`) are always unknown, never libraries.
- Two sources of one name with no header, in different folders, are separate modules named in full, with `_2` style suffixes if still equal.
- The module count is the same whether or not a file is vendored only through `c_module_map`, which ignores vendored files the same way.
- Module names are built with `sanitize` from the [[Ident Module]], which every parser shares.

## See also

- [[_index]]
- [[Cfamily Module]]
