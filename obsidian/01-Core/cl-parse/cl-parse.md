---
tags: [core, cl-parse]
---

# cl-parse

> Source parsing and symbol extraction for CodeLore.

## What it does

cl-parse turns a repository's source files into facts: symbols, imports, calls, type references and package data from build files. It also reads the GitHub Actions workflow files into facts. It uses tree-sitter grammars for Rust, Python, TypeScript and JavaScript, Java, Kotlin, C#, Go, C and C++, and needs no compiler. The index crate stores what it returns. The wiki, the dependency graph and the risk tools all rest on these facts.

## Source

- `crates/cl-parse/Cargo.toml` — package manifest
- `crates/cl-parse/src/lib.rs` — crate root

## How it works

The crate is a library with one module per language, plus modules that read build files as data and never run them (Cargo, Go, Gradle, CMake, tsconfig and package.json, Python roots, C dependency files) and [[Actions Module]], which reads a workflow file as YAML. `lib.rs` declares them and re-exports the main entry points, including `CFG_TEST_ATTR`, the marker for items compiled only for tests, and the `Workflow`, `Job`, `Step` and `Trigger` types. One module, `ident`, is private: it holds `sanitize`, which turns a folder or file name into a segment of a qualified name.

`scan_repo` in [[Scan Module]] is the front door. It lists files with `list_files`, then scans that list: it reads each `Cargo.toml` through [[Workspace Module]], reads the other build files, reads the workflow files, and sends each source file to its parser, for example `parse_rust`, `parse_python`, `parse_typescript_with`, `parse_java`, `parse_go` or `parse_c`. It returns a `RepoFacts` value. A listed file that is gone when the scan reads it, deleted or replaced by a folder, is left out and logged at Info, through the `log` crate. Any other read error fails the scan. `Unlisted` from the same module tells, from a path alone, whether the walk would never list it, so a caller can skip a change that cannot affect the wiki.

The parsers only see one file at a time, so names stay unresolved. After parsing, `link_imports` in [[Lang Module]] sorts each import into repository code, an outside package or a language's own library. [[Resolve Module]] then links a call or type name to the symbol it means, using imports and the crate layout. [[Lang Module]] also holds the helpers and the fact collector [[Sink]] shared by the extractors.

## Items

Modules:

- [[Actions Module]] — GitHub Actions workflow files read into facts: the events that start a workflow, its jobs and their steps, and the names of the secrets and environment variables it uses.
- [[C Module]] — C and C++ symbol and fact extraction, one walker for both languages.
- [[Cdeps Module]] — the files a C or C++ project names its libraries in, other than `CMakeLists.txt` (see `cmake.rs`): `vcpkg.json`, `conanfile.txt`, `conanfile.py` and `conan.lock`.
- [[Cfamily Module]] — what the scan decides about C and C++ before and after it parses a file: which language a `.h` is, which header and source form one module, what an `#include` names, and how the parts of a declaration become one symbol.
- [[Cmake Module]] — A reader of `CMakeLists.txt`, for what a repository's units need: the targets and the files each lists, the include directories, the links between targets, the libraries the project asks for and the tests it registers with CTest.
- [[Csharp Module]] — C# symbol and fact extraction.
- [[Go Module]] — go symbol and fact extraction.
- [[Gomod Module]] — what Go's build files say: `go.mod`, `go.work` and `go.sum`, read as text.
- [[Gradle Module]] — Gradle's version catalog, `gradle/libs.versions.toml`, read as TOML.
- [[Ident Module]] — names made from paths: a folder or a file name as a segment of a qualified name.
- [[Java Module]] — Java symbol and fact extraction.
- [[Jsbuild Module]] — what the build files of a JavaScript or TypeScript repository say, read as data and never run: `tsconfig.json` and `jsconfig.json` (`baseUrl`, `paths`, `extends`), `package.json` (name, entry points, workspaces, the package manager), `pnpm-workspace.yaml`, and the lock files of npm, pnpm, Yarn and Bun.
- [[Kotlin Module]] — Kotlin symbol and fact extraction.
- [[Lang Module]] — plumbing shared by the Python, TypeScript, Java, Kotlin, C# and Go extractors: the fact sink, text helpers, the file-to-module mapping and import classification.
- [[Pyroots Module]] — where Python's import names start: the folders an absolute import is taken from, read from the build files (`pyproject.toml`, `setup.cfg`, `setup.py`) and never run.
- [[Python Module]] — Python symbol and fact extraction.
- [[Resolve Module]] — name resolution without a compiler.
- [[Rust Module]] — Rust symbol and fact extraction.
- [[Scan Module]] — walk a repository and produce every fact the index needs.
- [[Typescript Module]] — TypeScript and TSX symbol and fact extraction.
- [[Workspace Module]] — Cargo package discovery and the file-to-module mapping.

## Depends on

- [[C Module]] — uses `BLOCK_TESTS`, `Ctx`, `DECLARATION_ATTR`, `Declared`
- [[Resolve Module]] — uses `COMMON_CSHARP_METHODS`, `COMMON_C_METHODS`, `COMMON_GO_METHODS`, `COMMON_KOTLIN_METHODS`
- [[C Module (resolve)]] — uses `CBareIndex`, `C_INCLUDE_DEPTH`, `add`, `ended`
- [[Sink]] — uses `Sink`, `between`, `import_external`, `inherits`
- [[Lang Module]] — uses `collapse`, `field_all`, `named`, `split_qualified`
- [[Edges Module]] — uses `Found`, `add`, `callable`
- [[Typescript Module]] — uses `Ctx`, `string`, `target`
- [[Language]] — uses `Language`, `from_path`, `is_c_family`

## Used by

- [[Resolve Module]] — from `a_bare_name_gives_the_same_answer_cached_and_scanned`, `a_c_bare_name_gives_the_same_answer_grouped_and_scanned`, `a_cpp_method_name_that_every_class_declares_costs_what_the_caller_sees`, `a_header_nobody_includes_is_seen_by_no_other_module_at_no_cost`
- [[Resolver]] — from `new`, `resolve_abs`
- [[C Module]] — from `parse_c`
- [[Typescript Module]] — from `item`

## Tested by

239 tests inline in the crate's source files.

```sh
cargo test -p cl-parse
```

## What the tests protect

All the tests of this crate are written inside its source files. There is no test folder, and `cargo test -p cl-parse` runs them all. They need no network and no tool beyond the Rust toolchain.

Three kinds of test stand here:

- Extractor tests. Each language module parses a sample file and checks the symbols, signatures, docs, visibility, imports, calls (with their place in the source), type and value references and inheritance. A broken source must still give facts and set the error flag.
- Build-file readers. Cargo, Go, Gradle, CMake, the C dependency files, the JavaScript build files, the Python roots and the workflow files are fed small texts and must give the right packages, roots, targets, dependencies and jobs. A text that does not parse gives nothing, not an error.
- Scan tests under `crates/cl-parse/src/scan/tests/`. They write a fixture repository to a temporary folder and run `scan_repo`: they check which files are listed, the symbols, the edges with their confidence, outside uses, the workflow files, and the language-specific linking. Scanning twice gives equal facts. A listing older than the files is tested too: a manifest, a source file and a workflow that were deleted, or that a folder replaced, after the listing are left out of every record. On Windows, a file another program holds open still fails the scan.

The tests of the wiki crate scan fixtures, but they check the wiki, not the facts.

Left unprotected: the grammar versions are not pinned by a test, so a grammar upgrade shows up only where a sample uses the changed node. Resolution is a guess and no test measures how often it is right on real code. The size limit and non-UTF-8 source files in a source scan are not tested.

## Gotchas

- Resolution works without a compiler. It is a best guess from imports and names, so macros, trait dispatch and generated code can stay unresolved.
- Each language module extracts what it can from the syntax tree. Code that fails to parse well gives fewer facts, not an error.
- Build files and workflow files are only read, never run. A value that a build script computes is not seen.
- Each tree-sitter grammar is a separate dependency with its own version (see [[tree_sitter]]), so a grammar upgrade can change which node kinds the extractors see.
- Workflow files are read with `serde-saphyr` 3, default features off and only `deserialize` on, so the YAML rules of that library decide what a workflow file is. Version 3 keeps the key `on` as text, where 2.x read it as the boolean true; `crates/cl-parse/src/actions.rs` still accepts the key `true` as well.
- What the walk leaves out is named in `.gitignore` and in `.codeloreignore`. The older `.codewikiignore` is still read, and the new file wins where both name a path.
- A linked git worktree inside the repository is left out only when its code is read already. A worktree that is the only copy stays.
- Every scan ends with one Info line that splits its time into the build files, parsing, linking imports and resolving names. `scripts/sync-scale.ps1` reads that line to judge which stage grows too fast with the size of a repository, so keep its wording when you change it, or change the script too.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
