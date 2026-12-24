---
tags: [core, cl-parse, module]
---

# Cfamily Module

> What the scan decides about C and C++ before and after it parses a file: which language a `.h` is, which header and source form one module, what an `#include` names, and how the parts of a declaration become one symbol.

## What it does

The walker in [[C Module]] reads one C or C++ file. This module does the work that needs all files: it decides whether a `.h` is C or C++, groups a header and its source into one module, resolves what each `#include` means, skips vendored code, and merges the pieces of a declaration (prototype, definition, out-of-line method) into one symbol. It is the shared helper layer for the scan, the units, the test map and the health checks.

## Source

- `crates/cl-parse/src/cfamily.rs` — module `cl_parse::cfamily`

## How it works

Two phases around the parse.

Before parsing, [[CPlan]] `build` classifies every file, names modules with `module_names`, and reads CMake and package files. `c_module_map` is a lighter form that returns only the module of each file, for callers that need no includes.

After parsing, `merge` takes every file's symbols and:

1. Gives each out-of-line definition (`Foo::bar`) its class. It looks in the same module first, then by name across the repository.
2. Folds symbols with the same qualified name into one. Headers go first, so the symbol sits where it is declared, and the defining sources are listed as `impl:` attributes (`join_parts`).
3. Merges a function that one module's header declares and another module defines (`fold_declared_elsewhere`). For each definition it takes the few headers that declare its name and asks `within_three` whether each is the module itself or reachable through three includes at most. It does not list everything the module sees. `within_three` checks from the side with fewer entries: what an included module includes, or what includes the target. Behind an umbrella header the cost per source stays a few includes. The fold happens only when exactly one such declaration matches.
4. Lowers visibility for things only a source file uses: macros become private, other public functions and statics become crate level, except entry points such as `main`.
5. Rewrites calls and references that named a renamed symbol.

Small helpers (`is_header`, `is_source`, `dir_of`, `stem_of`, `is_vendored`) work on path text only.

## Items

- `pub const VENDORED_DIRS: [&str; 9]` — folders that hold other people's code.
- `const CONTAINER_DIRS: [&str; 6]` — folders whose name is no part of a module's name.
- `pub fn is_header(path: &str) -> bool` — public function, returns `bool`; called by `CPlan::build`, `c_module_map`, `declares_for_others`, `is_c_api` and 2 more.
- `pub fn is_source(path: &str) -> bool` — public function, returns `bool`; called by `CPlan::build`, `c_module_map`, `module_names`.
- `fn extension(path: &str) -> Option<String>` — private function, returns `Option<String>`; called by `is_header`, `is_source`.
- `fn dir_of(path: &str) -> &str` — private function, returns `&str`; called by `CPlan::build`, `CPlan::find`, `CPlan::include_dirs`, `module_names`.
- `fn stem_of(path: &str) -> &str` — private function, returns `&str`; called by `CPlan::build`, `module_names`.
- `fn is_vendored(path: &str) -> bool` — private function, returns `bool`; called by `CPlan::build`, `c_module_map`.
- `fn vendored_library(path: &str) -> Option<String>` — the folder of a vendored file that names its library: the one under the vendor folder (`third_party/fmt/include/fmt/core.h` is `fmt`).
- `pub fn looks_cpp(text: &str) -> bool` — whether a header's text uses what only C++ has. The blocks C headers keep for C++ callers (`#ifdef __cplusplus`) are left out.
- `fn strip_comments(line: &str, in_comment: &mut bool) -> String` — `code` of a line without its comments and string contents.
- [[CPlan]] — what the scan knows about the C and C++ files of one repository.
- `pub fn c_module_map(paths: &[String]) -> HashMap<String, String>` — the module of every C and C++ file of a repository, by path; a file in a vendored tree has none. What the scan and the units both go by.
- `fn module_names(own: &[&&String]) -> HashMap<String, String>` — private function, returns `HashMap<String, String>`; called by `CPlan::build`, `c_module_map`.
- `declared_libraries` — the libraries the repository declares, in the order it does.
- `fn normalize(path: &str) -> Option<String>` — private function, returns `Option<String>`; called by `CPlan::find`.
- `pub fn declares_for_others(file: &str) -> bool` — true for a file of a header's kind, where a name is declared for others.
- `pub fn merge(files: &mut [(String, ParsedFile)], plan: &CPlan) -> Vec<Symbol>` — apply what only all the files together tell: the class an out-of-line definition belongs to, one symbol for a declaration and its definition, and the modules. Returns the symbols of every C and C++ file; the facts that mention a symbol that was renamed are rewritten in `files`.
- `fn join_parts(base: &mut Symbol, part: &Symbol)` — fold `part`, another declaration or definition of the symbol `base`.
- `within_three` — whether `to` is `from` or a module reachable from it through three includes at most. Each definition asks this of the few headers that declare its name: listing everything its module sees instead costs every header for each source that includes an umbrella header.

And 16 more items.

## Depends on

- [[C Module]] — uses `DECLARATION_ATTR`, `ENTRY_NAMES`, `IMPL_ATTR`, `OUTLINE_ATTR`
- [[Cdeps Module]] — uses `parse_conan_lock`, `parse_conanfile_py`, `parse_conanfile_txt`, `parse_vcpkg`
- [[SymbolKind]] — uses `SymbolKind`, `is_type`
- [[CPlan]] — uses `CPlan`, `find`
- [[Ident Module]] — uses `sanitize`
- [[Symbol]] — uses `Symbol`
- [[Cmake]] — uses `Cmake`
- [[ParsedFile]] — uses `ParsedFile`

## Used by

- [[CPlan]] — from `build`, `find`, `include`, `include_dirs`
- [[Scan Module]] — from `settle_c_family`
- [[Health Module]] — from `is_c_api`
- [[C Module (testmap)]] — from `add_c_pair_dependents`
- [[Detect Module]] — from `is_c_entry`
- [[Discover Module]] — from `new`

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

The inline tests (in `crates/cl-parse/src/cfamily/tests.rs`) cover the path-and-text decisions that come before the parse: `looks_cpp`, the language of a `.h`, the module a file belongs to, and the meaning of an `#include`. They build a `CPlan` from in-memory files and assert on its result. See [[CPlan]] for those promises.

They also hold the include reach of `merge`. `within_three` must answer exactly as a plain walk of three levels does, over chains, cycles, a hub and modules that include nothing. A definition behind an umbrella header, with hundreds of headers and sources, must join the declaration of its own header with the defining source listed, and the number of includes followed must stay a small multiple of the number of sources.

End to end tests in `cl-wiki` hold more of the result. `crates/cl-wiki/tests/pipeline/languages_b.rs` scans a C project and a C++ project and reads the notes: a header and its source are one module with the source named as implementation, a typedef'd struct is one type, a class declared in a header and defined in a source is one type with the methods of both, and the standard library is no integration. `crates/cl-wiki/tests/testmap/c_cpp.rs` checks that a source is reached through its header. `crates/cl-wiki/tests/testmap/js_py.rs` has one test that also maps a C++ project, and checks that a scan and the index give the same map.

The health, briefing, test-file, link, note-explaining and Python pipeline tests use no C or C++ file. `crates/cl-wiki/tests/pipeline/links.rs` checks links between notes of Rust crates only, so it holds nothing about this module.

Left unprotected: the lowering of visibility for macros and statics, the rewrite of calls to renamed symbols, and the fold of a definition into a header of another module when two headers declare the name. A bug there changes notes without any test noticing.

## Gotchas

- Vendored folders (`third_party`, `vendor`, `external`, `deps` and the like) are skipped only when the repository has C or C++ outside them.
- `merge` empties the `symbols` of every C file in `files` and returns them all. A caller must use the returned list, not the per-file one.
- Matching a header to a source in different folders works only when each is the only one of its name. Otherwise they stay separate modules. Same-named modules get their full path as a name, and a `_2` style suffix only if those collide too.
- Include reach is limited to three hops (`within_three`), so a deep include chain can leave a definition unmerged. A declaration is folded only if exactly one candidate header is within reach.
- Conditions of `#if` are never evaluated, in this module or in the walker.
- `module_name` makes each folder or file name safe with `sanitize`, which lives in the [[Ident Module]], shared by every parser. A change there changes the module names of all languages, not only C.

## See also

- [[_index]]
- [[cl-parse]]
