---
tags: [core, cl-wiki]
---

# JvmTests

> Java and Kotlin tests, run by Gradle or Maven.

## What it does

`JvmTests` is the Java and Kotlin entry of the test map. A file is a test file when it is test code by name or sits in a Gradle source set such as `src/test`, `src/commonTest` or `src/jvmTest`. One command runs a module's tests of both languages, so the two share this entry. It tells a developer which command runs the tests that a change can break.

## Source

- `crates/cl-wiki/src/testmap/jvm.rs` — definition of `JvmTests`

## How it works

`module` walks up from the file to the nearest folder with a build file. `classes` finds the outermost type above each test and writes its dotted name. It adds `*` when a nested class also holds tests, and drops a plain name that a starred one already covers.

If the module has a Gradle file, `gradle` finds the build root (the folder of `settings.gradle`), uses `./gradlew` when the wrapper exists, and builds the project path with `:`. The task follows the source set: `test`, a target set like `jvmTest`, or `allTests` for `commonTest`, which takes no filter. Each class becomes a `--tests` option. Otherwise `maven` looks for an aggregator `pom.xml` with `<modules>` above the module and picks it with `-pl`; classes become `-Dtest=` simple names. With more than `MAX_JVM_CLASSES` classes the module runs whole. `commands` merges per-file commands into one run per module and task.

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

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The Java and Kotlin tests of the map run `JvmTests` on Gradle modules, a Kotlin Multiplatform module, a nested Gradle build with no wrapper, and two Maven builds. They hold the exact command for each: `./gradlew :core:test --tests` with the class name, a star after a class that has a nested class with tests, `allTests` for shared multiplatform tests and `jvmTest` with a filter for a target set, `gradle -p` for a build without a wrapper, `mvn -f` for a single module and `-pl` below an aggregator. They also hold that a Java change reaches the Kotlin tests too, that two changes in one module are one run while modules are separate runs, that a test in another module reaches the code it imports, and that too many test classes in one module run the module whole. A shared test checks that the map from a scan equals the map from the index, on this fixture too.

Unprotected: a module with both Gradle and Maven files, and a `projectDir` set in `settings.gradle`.

## Gotchas

- Gradle wins when a module has both Gradle and Maven files.
- A `projectDir` set in `settings.gradle` is not read; the project path comes from folders.
- `commonTest` runs through `allTests` with no class filter.
- Maven filters by simple class name, so two classes with one name in different packages both run.

## See also

- [[_index]]
- [[Jvm Module]]
