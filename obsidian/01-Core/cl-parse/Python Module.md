---
tags: [core, cl-parse, module]
---

# Python Module

> Python symbol and fact extraction.

## What it does

This module reads one Python file and turns it into a [[ParsedFile]]: the module, its classes, functions and methods, and which names each one calls, uses, imports or extends. It is the Python front end of the scanner and works on the tree-sitter syntax tree, using the node names in the grammar's `node-types.json`. No query files are used.

## Source

- `crates/cl-parse/src/python.rs` — module `cl_parse::python`

## How it works

`parse_python` gets the file path, the module name (such as `pkg::util`), whether the file is a package (`__init__.py`) and the text. It first collects the "roots": names bound by imports and top-level definitions. Only a dotted call that starts at a root is treated as a path. It then records the module symbol with its docstring and finds the names bound in the file with `bindings`.

It then walks the tree. A `def` becomes a function, or a method when it sits inside a class. A `class` becomes a class, and its plain base names are recorded as inheritance. Decorators become attributes. For a method, the first parameter (usually `self`) is remembered, so `self.name()` is a call on the enclosing class.

`call` sorts calls into three cases. A bare name is a plain call. A dotted call whose start is a root is a path. Anything else is a method call on a receiver of unknown type. Imports are stored as written, with relative ones made absolute. [[Scan Module]] and [[Lang Module]] sort out later which of them name repository code.

## Items

- `parse_python` — parse one Python source file. `module` is the qualified module the file defines, for example `pkg::util`; `is_package` is true for `__init__.py`, which changes what a relative import is relative to. Imports are recorded as written (relative ones made absolute); the scanner decides afterwards which of them name repository modules.
- `pub const MAIN_GUARD_ATTR: &str` — attribute recorded on the module symbol of a file that runs as a script: it has a top-level `if __name__ == "__main__":` block.
- `fn has_main_guard(root: Node, src: &[u8]) -> bool` — true when the file has a top-level `if __name__ == "__main__":`.
- `fn text<'a>(node: Node, src: &'a [u8]) -> &'a str` — private function, returns `&'a str`; called by `has_main_guard`, `pattern_names`.
- `fn pattern_names(node: Node, src: &[u8], out: &mut HashSet<String>)` — names bound by an assignment target, loop variable or `as` clause.
- `fn bindings(node: Node, src: &[u8], out: &mut HashSet<String>)` — names bound anywhere in a scope, not descending into nested scopes.

And 4 more private items with no comment.

## Depends on

- [[Lang Module]] — uses `collapse`, `dedent`, `dotted`, `field_all`
- [[Sink]] — uses `Sink`, `between`, `inherits`, `new`
- [[Error]] — uses `external`, `invalid`
- [[Error Module]] — uses `Result`
- [[Visibility]] — uses `Visibility`
- [[ParsedFile]] — uses `ParsedFile`

## Used by

- [[Scan Module]] — from `parse_other`
- [[Discover Module]] — from `entries_of`

## Tested by

6 tests inline in `crates/cl-parse/src/python.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`

```sh
cargo test -p cl-parse --lib python::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The six inline tests parse one sample Python file and a few short sources with `parse_python`.

They hold in place:

- Symbols: the module symbol with its docstring and dotted signature, functions, nested functions, classes with their base list, methods, and a `type` alias. Names with one leading underscore and functions nested in functions are private, while `__repr__` stays public. A decorated method's range covers its decorator.
- The `__main__` guard attribute lands on the module symbol only for a real top-level `if __name__ == "__main__":` block.
- Imports are flattened: plain, aliased, `from` imports, globs and relative imports resolved against the package, with a different start for an `__init__.py`. `import os.path` gives both `os` and `os.path`.
- Calls: a bare name is a plain call, `self.x()` is a method call on the enclosing class, a call through an imported module is a path, and a call on a local value or a chained result is a method call of unknown type. A call knows its byte offset and comes out in source order.
- A name rebound inside a function is not a reference to the module-level one.
- Plain base classes become inheritance facts, in order, and `metaclass=Meta` gives none.
- Broken source sets `has_errors`.

The `cl-wiki` tests reach this code through full scans and assert on the generated wiki, not on Python facts. The pipeline tests check a Python `src` layout end to end. The test map tests in `crates/cl-wiki/tests/testmap/js_py.rs` read pytest and unittest files through this parser: `test_` functions and `Test*` classes are found, a helper class and `conftest.py` are not tests. The health and explanation tests scan Rust fixtures only.

Left unprotected: `Generic[T]` as a base, async functions, lambdas, comprehensions and `match` statements.

## Gotchas

- A name bound locally (assignment, loop variable, `as`, parameter) hides a module-level symbol of the same name. Uses of it are not recorded as references.
- A top-level `if __name__ == "__main__":` adds the attribute `__main__` to the module symbol. Other code uses it to tell scripts from libraries.
- A name starting with one underscore is private, as is anything nested inside a function. Names like `__init__` are public.
- Only plain names count as base classes. `metaclass=Meta` and `Generic[T]` give no inheritance.
- `import a.b.c` records two imports: the name `a` it binds, and the path `a.b.c` it loads.
- A name rebound at module level, like `handler = wrap(handler)`, stays a function.

## See also

- [[_index]]
- [[cl-parse]]
