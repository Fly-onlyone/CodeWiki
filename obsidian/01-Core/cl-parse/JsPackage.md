---
tags: [core, cl-parse]
---

# JsPackage

> A package of the repository: a `package.json` with a name.

## What it does

Holds one `package.json` of the repository: its folder, its name and its parsed JSON. [[JsRepo]] builds one for every `package.json` it can read as JSON. A file with no `name` gets an empty name, so no import can find it by name. The scanner asks a package for its dependencies and for the files a bare import of it may mean.

## Source

- `crates/cl-parse/src/jsbuild.rs` — definition of `JsPackage`

## How it works

`dependencies` reads four tables in order: `dependencies`, `devDependencies`, `peerDependencies`, `optionalDependencies`. A spec that is not a string becomes an empty string.

`entry_specs` lists the files an import of the package name may mean, best first. First the targets of `exports` for `.`, found by `export_targets`. If `exports` has no key starting with a dot, the whole value counts as the root. Then come `source`, `module`, `main`, `types` and `typings`. `export_targets` walks an `exports` value and puts the conditions a bundler or runtime picks first before the rest: `source`, `import`, `module`, `default`, `require`, `node`, `types`, `browser`.

`subpath_specs` does the same for `./sub`. It matches every `exports` key with `match_pattern`, and a `*` in the key is replaced in the target by what the pattern captured. The results are paths as written in the file, often into build output. `resolve_js_entry` in [[Jsbuild Module]] later maps them to source files, trying `src` when a path points into `dist`, `build`, `lib` or `out`.

## Items

Declared as `pub struct JsPackage`.

Members:

- `pub fn dependencies(&self) -> Vec<(String, String)>` — every table of `package.json` that names the packages it needs.
- `pub fn json(&self) -> &Value` — public method, returns `&Value`.
- `fn entry_specs(&self) -> Vec<String>` — files a bare import of the package may mean, best first: the targets of `exports` for `.`, then `source`, `module`, `main`, `types`.
- `fn subpath_specs(&self, sub: &str) -> Vec<String>` — targets of `exports` for the subpath `./sub`, patterns with `*` included.

## Depends on

- [[Jsbuild Module]] — uses `export_targets`, `match_pattern`

## Used by

- [[JsRepo]] — from `JsRepo`, `member_at`, `members`, `package_at`
- [[Js Module]] — from `command`, `package_runner`

## Tested by

10 tests in `crates/cl-parse/src/jsbuild/tests.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`
- and 4 more

```sh
cargo test -p cl-parse --lib jsbuild::tests::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

No test builds a `JsPackage` alone. The tests in `crates/cl-parse/src/jsbuild/tests.rs` reach it through `JsRepo::read` and `resolve_member`:

- A workspace test reads packages with `exports` for `.` (with `types` and `import` conditions), the subpath `./button`, and `main`. `resolve_member` finds the source file behind each, maps a path into `dist` to the file under `src`, and gives `None` for an excluded or unknown package and for a name that only shares a prefix with a member.
- A second test holds that a specifier names the longest member name, that of two members with one name the later one wins, and that an empty name never matches.
- The package manager tests read the `packageManager` field through the package's JSON, and check that the field wins over a lock file.
- The lock file tests do not go through `dependencies`: they hand a name and a requirement straight to the lock reader.

`dependencies` is checked only from outside. The wiki pipeline tests scan TypeScript, React, pnpm workspace, Yarn and Bun projects, and check that the written integration notes name the declaring file, the declared range and the locked version. One of them gives a nameless `package.json` a name and checks that the notes move with the package. The JavaScript test-map tests in `crates/cl-wiki/tests/testmap/js_py.rs` build a pnpm workspace in which one package imports another by its name. The Rust, C#, Go and C++ fixtures, the health tests and the link tests hold no `package.json`.

Left unprotected: the order of the four dependency tables, a spec that is not a string, the order in which `entry_specs` tries `source`, `module`, `main`, `types` and `typings`, the condition order of `export_targets`, and a `*` pattern in `exports`. A string `exports` giving no subpaths is not pinned either.

## Gotchas

- `entry_specs` and `subpath_specs` are private. Callers go through `JsRepo::resolve_member`.
- Only `exports` of the object form is read for subpaths. A string `exports` gives none.
- The `package.json` is kept whole in a private field. Use `json` to read it.

## See also

- [[_index]]
- [[Jsbuild Module]]
