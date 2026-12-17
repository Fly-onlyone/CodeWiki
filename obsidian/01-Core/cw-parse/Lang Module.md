---
tags: [core, cw-parse, module]
---

# Lang Module

> Plumbing shared by the Python, TypeScript, Java, Kotlin, C# and Go extractors: the fact sink, text helpers, the file-to-module mapping and import classification.

## What it does

This module holds what all the language extractors share: [[Python Module]], [[Typescript Module]], [[Java Module]], [[Kotlin Module]], [[Csharp Module]] and [[Go Module]]. That is the fact collector [[Sink]], small text helpers, the rules that map a file path to a module name, and the step that sorts imports into repository code, outside packages and a language's own library. Names use `::` between segments in every language, so one resolver serves all of them. Python's `pkg.util.shout` becomes `pkg::util::shout`.

## Source

- `crates/cw-parse/src/lang.rs` — module `cw_parse::lang`

## How it works

The helpers are small. `named` and `field_all` list tree-sitter children. `dotted` and `split_qualified` cut names into segments. `collapse` squeezes a declaration into one line, drops a trailing `{`, `:`, `;` or `=`, and cuts it to 300 characters. `block_doc` reads a doc comment that starts with `/**`. `dedent` strips shared indent. `marker_name` reads a decorator name after `@`.

Path rules: `python_module` hands over to [[PythonRoots]]. `ts_module` is the path without the extension, each segment made a valid identifier by `sanitize`. `java_default_package` and `csharp_default_namespace` use the directory, also through `sanitize`. `sanitize` itself lives in [[Ident Module]]; this module only imports it. `resolve_ts_import` follows a relative TypeScript import by trying the path, then each extension, then an `index` file.

`link_imports` runs once after all files are parsed. It builds the set of repository modules per language, then rewrites each file's imports:

- Python: repository modules first, then modules next to the script, then the standard library list (dropped), else an external package.
- Java and Kotlin: one shared package set. `java`, `javax`, `jdk`, `sun` (and `kotlin` for Kotlin) are dropped; the rest is external.
- C#: `global using` lines are spread over every namespace. Platform namespaces (`System`, a few `Microsoft.*`) are dropped. Other outside namespaces are matched to a NuGet id from project files (`nuget_ids`), else named by their root.
- Go: an import is a whole package. It is a repository package (its segments pass through `sanitize`), dropped as standard library or generated code, or an outside module found from `go.mod` requires or a guess from the host (`GoBuild`).

An external import keeps one segment naming the package, and what it takes goes in the `external` field.

## Items

- `pub(crate) fn named(node: Node) -> Vec<Node>` — named children of `node`, collected so the tree can be walked while the extractor is mutated.
- `pub(crate) fn field_all<'t>(node: Node<'t>, name: &str) -> Vec<Node<'t>>` — every child stored under the field `name`.
- `pub(crate) fn split_qualified(qualified: &str) -> Vec<String>` — internal function, returns `Vec<String>`; called by `Extractor::export`, `Extractor::import_from`, `Extractor::qualify`, `Extractor::qualify_in` and 3 more.
- `pub(crate) fn dotted(text: &str) -> Vec<String>` — segments of a dotted name such as `pkg.util.shout`.
- `pub(crate) fn collapse(raw: &str) -> String` — declaration text with whitespace collapsed and the body opener removed.
- `pub(crate) fn dedent(text: &str) -> String` — remove the indentation shared by the lines after the first.
- `pub(crate) fn block_doc(comment: &str) -> Option<String>` — text of a `/** ... */` comment with the markers and leading stars removed. Returns `None` for any other comment.
- `pub(crate) fn starts_uppercase(name: &str) -> bool` — internal function, returns `bool`; called by `Extractor::call_by_name`, `Extractor::invocation`, `Extractor::member_call`, `Extractor::walk`.
- `pub(crate) fn is_generic_param(name: &str) -> bool` — single uppercase letters are almost always generic parameters.
- `pub(crate) fn marker_name(text: &str) -> String` — name of a decorator or annotation: the text after `@` up to its arguments.
- [[Sink]] — collects the facts of one file.
- `pub fn python_module(files: &HashSet<&str>, path: &str) -> (String, bool)` — module a Python file defines, and whether the file is a package (`__init__.py`). The name starts at the outermost directory that has an `__init__.py`, so it matches what `import` statements write. A file outside any package is named by its path from the repository root, minus a leading `src` or `lib`.
- `pub fn ts_module(path: &str) -> String` — module a TypeScript file defines: its path without the extension.
- `pub fn resolve_ts_import(files: &HashSet<&str>, from: &str, spec: &str) -> Option<String>` — file a relative TypeScript import specifier names, as written in `from`. Tries the specifier itself, then each source extension, then an `index` file in a directory of that name. Non-relative specifiers return `None`.
- `pub(crate) fn ts_package(spec: &str) -> Option<String>` — package a non-relative TypeScript import specifier names, or `None` when it is a Node.js builtin or a path alias whose target is not known.
- `pub(crate) fn java_default_package(path: &str) -> String` — module used for a Java file with no `package` declaration: its directory.
- `pub(crate) fn csharp_default_namespace(path: &str) -> String` — module used for a C# file with no `namespace` declaration (the global namespace): its directory.
- `pub(crate) fn nuget_ids(xml: &str) -> Vec<String>` — the NuGet package ids a project or props file names, in a `PackageReference` or a `PackageVersion`.
- `pub(crate) struct GoBuild` — what the repository's Go build files say, which turns an import path into a package of the repository or a module outside it.
- `pub(crate) fn link_imports(parsed: &mut [(String, ParsedFile)], nuget: &[String], go: &GoBuild)` — decide, for every Python, Java, Kotlin, C# and Go import, whether it names repository code, an outside package, or the language's own library. Imports of the last kind are dropped. Also records which Python package holds which module.

And 16 more items.

## Depends on

- [[Language]] — uses `Language`, `from_path`
- [[Ident Module]] — uses `sanitize`
- [[Jsbuild Module]] — uses `resolve_source`
- [[Rust Module]] — uses `ModDecl`
- [[GoModules]] — uses `GoModules`
- [[ParsedFile]] — uses `ParsedFile`
- [[UseImport]] — uses `UseImport`

## Used by

- [[Kotlin Module]] — from `annotation_name`, `before_lambda`, `call`, `call_by_name`
- [[cw-parse]] — from `bases`, `block_test`, `declaration_in`, `enumerators`
- [[Typescript Module]] — from `bindings`, `children`, `class`, `class_body`
- [[Csharp Module]] — from `base_list`, `declarators`, `doc`, `field`
- [[Go Module]] — from `assertion_target`, `collect_locals`, `function`, `imports`
- [[Java Module]] — from `children`, `doc`, `enum_constant`, `field`
- [[Python Module]] — from `bindings`, `block`, `class`, `collect_roots`
- [[C Module]] — from `comment_text`, `declared`, `define`, `has_qualifier`

## Tested by

5 tests inline in `crates/cw-parse/src/lang.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`

```sh
cargo test -p cw-parse --lib lang::
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test testmap
```

## What the tests protect

The inline tests cover the path and text rules of this module:

- A Python file is named after its outermost package folder, and a script outside any package is named by its path.
- A relative TypeScript import resolves to a file by trying the path, each extension and an `index` file. A non-relative one gives `None`.
- `ts_package` names an outside package, and gives none for a Node built-in or an alias such as `@/x`.
- A C# namespace is mapped to its NuGet package, with platform namespaces left out (`System` is not `Systematic`).
- `collapse` and the other text helpers clean declaration text.

The heavy part, `link_imports`, has no inline test. The `cw-wiki` scan tests (pipeline and test map) hold it from the outside: they scan repositories in several languages and check the written notes. Repository imports become links, outside packages appear as integrations with versions, and the language's own library is dropped. The JavaScript and Python unit tests show a React project whose aliases link modules, and a Python project whose imports of `requests` make one integration with the right count. A failing pipeline test therefore says an import was classified differently, but not which language branch did it. The health and explanation tests scan Rust fixtures, which this module does not sort, so they check no import class.

Left unprotected: the Python standard library list, the Node built-in list, the Java rule that keeps two segments of an outside package, the Go branch (generated code, host guess, `go.mod` requires), `block_doc`, `dedent` and `marker_name` have no direct test I found. A module missing from a fixed list would be treated as an outside package, and nothing would flag it. The registering of Python package modules is not asserted either.

## Gotchas

- The Python standard library list and the Node built-in list are fixed arrays. A module missing from them is treated as an outside package.
- A Java external package keeps at most two segments, so `org.junit.Test` belongs to `org.junit`.
- A TypeScript spec starting with `@/`, `~`, `#` or a path is treated as an alias and gives no package, because its target is unknown.
- A Python script outside any package also finds sibling modules, since its own folder is on the import path.
- `link_imports` also adds a module declaration for Python packages, so the resolver can find a module under its parent.
- Only `System` and four named `Microsoft.*` namespaces count as the .NET platform. Any other `Microsoft.*` namespace is a package. `Systematic` is not `System`.
- For Go, a path under a module of the repository that has no such package names nothing and is dropped.
- A C# file with no namespace is named by its directory, so two folders give two modules.

## See also

- [[_index]]
- [[cw-parse]]
