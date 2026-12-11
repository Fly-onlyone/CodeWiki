---
tags: [core, cw-wiki]
---

# JvmTests

> Java and Kotlin tests, run by Gradle or Maven.

## What it does

A file is a test file when it is test code by name or by its Gradle source set (`src/test`, `src/commonTest`, `src/jvmTest`). One command runs a module's tests of both languages, so the two share this entry.

## Source

- `crates/cw-wiki/src/testmap/jvm.rs` — definition of `JvmTests`

## How it works

What the functions of this type call:

1. `is_test_file` calls `is_jvm_test_file` in [[Detect Module]].
2. `command` calls `module`, then `classes`, then `is_gradle`, then `gradle`, then `maven`. `module` calls `parent_dir`, then `join_path` (both in [[Testmap Module]]). `classes` calls `is_jvm_test` in [[Jvm Module]].
3. `commands` calls `split_jvm_command` in [[Jvm Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

Declared as `pub(super) struct JvmTests`.

Members:

- `fn module(env: &Env, path: &str) -> Option<String>` — the folder of the module that owns `path`: the nearest one above it that holds a build file.
- `fn is_gradle(env: &Env, module: &str) -> bool` — private method, returns `bool`; called by `JvmTests::command`.
- `fn classes(env: &Env, path: &str) -> Vec<String>` — the classes a run is told to filter on: the type that stands outermost above each test, in the language's own name (`com.acme.AppTest`), with `*` after it when a nested class holds tests, which a filter on the outer class alone would miss.
- `fn gradle(env: &Env, module: &str, path: &str, classes: &[String]) -> String` — the Gradle command that runs `classes` of the module at `module`.
- `fn maven(env: &Env, module: &str, classes: &[String]) -> String` — the Maven command that runs `classes` of the module at `module`. A module below an aggregator `pom.xml` (one with `<modules>`) is picked with `-pl` from the aggregator's folder; a module of a build with no aggregator is the whole build and needs none.
- `fn language(&self) -> Language` — Java stands for both languages; see `covers`.
- `fn covers(&self, language: Language) -> bool` — true for Java and Kotlin.
- `fn is_test_file(&self, _: &Env, path: &str) -> bool` — true for a file `is_jvm_test_file` accepts.
- `fn command(&self, env: &Env, path: &str, _: TestKind, _: &[TestCase]) -> String` — gradle: `./gradlew :<project>:test --tests "<package.Class>"`, the option once for each class. Maven: `mvn -pl <module> test -Dtest=<Class>,<Class>`. The build tool is the one the file's module has a build file for, Gradle first; past `MAX_JVM_CLASSES` classes the module runs whole.
- `fn commands(&self, files: &[&ImpactedTestFile]) -> Vec<String>` — one run for each module and task, over every class of its impacted files; a file whose command names no class, and more than `MAX_JVM_CLASSES` classes, make the run the whole module.

## Depends on

- [[Testmap Module]] — uses `Env`, `ImpactedTestFile`, `TestCase`, `TestLanguage`
- [[Jvm Module]] — uses `JVM_BUILD_FILES`, `MAX_JVM_CLASSES`, `is_jvm_test`, `split_jvm_command`
- [[Detect Module]] — uses `is_jvm_test_file`
- [[Language]] — uses `Language`
- [[SymbolKind]] — uses `is_type`
- [[TestKind]] — uses `TestKind`

## Used by

- [[Testmap Module]] — from `LANGUAGES`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## See also

- [[_index]]
- [[Jvm Module]]
