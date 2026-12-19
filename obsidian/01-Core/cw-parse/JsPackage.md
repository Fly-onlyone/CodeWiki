---
tags: [core, cw-parse]
---

# JsPackage

> A package of the repository: a `package.json` with a name.

## What it does

Holds one `package.json` of the repository that has a name: its folder, its name and its raw JSON. [[JsRepo]] builds one for every `package.json` it can read. The scanner asks a package for its dependencies and for the files a bare import of it may mean.

## Source

- `crates/cw-parse/src/jsbuild.rs` — definition of `JsPackage`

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
- [[cw-wiki]] — from `js_deps`

## Tested by

10 tests inline in `crates/cw-parse/src/jsbuild.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cw-parse --lib jsbuild::tests::
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

No test builds a `JsPackage` alone. The tests in `crates/cw-parse/src/jsbuild/tests.rs` reach it through `JsRepo::read`:

- A workspace test reads a root `package.json` with `workspaces`, with an exclusion, and as an object. The members are named, and `resolve_member` finds the source file behind `exports` for `.`, behind the subpath `./button`, and behind `main`. It returns `None` for an excluded or unknown package, and for a name that only shares a prefix with a member.
- A second test holds that a specifier names the longest member name, and that of two members with one name the later one wins. Empty names never match.
- A package manager test reads the `packageManager` field of a package through `json`, and checks that the field wins over a lock file.
- The lock file tests do not go through `dependencies`: they hand a name and a requirement straight to the lock reader.

The pipeline tests of `cw-wiki` scan JavaScript and TypeScript workspaces and check that the written notes name a dependency with its declared and locked version. The JavaScript test-map tests in `crates/cw-wiki/tests/testmap/js_py.rs` build a pnpm workspace in which one package imports another by its name, and check the distance of the tests and the runner commands, which name the right package. They check notes and commands, not the order of the tables. The Rust, C#, Go and C++ fixtures in `crates/cw-wiki/tests/testmap.rs` and `crates/cw-wiki/tests/testmap/csharp_go.rs` hold no `package.json`, so they only pass through this code.

Left unprotected: the order of the four dependency tables, a spec that is not a string, the order in which `entry_specs` tries `source`, `module`, `main`, `types` and `typings`, the condition order of `export_targets`, and a `*` pattern in `exports` have no direct test that I found. A string `exports` giving no subpaths is not pinned either.

## Gotchas

- `entry_specs` and `subpath_specs` are private. Callers go through `JsRepo::resolve_member`.
- Only `exports` of the object form is read for subpaths. A string `exports` gives none.
- The `package.json` is kept whole in a private field. Use `json` to read it.

## See also

- [[_index]]
- [[Jsbuild Module]]
