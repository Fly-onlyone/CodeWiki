---
tags: [core, cl-wiki, module]
---

# Jvm Module

> Java and Kotlin tests: annotated test methods and Kotest specs, run by Gradle or Maven in the module that owns the file.

## What it does

This module holds the shared rules for Java and Kotlin tests in the test map: what counts as a test, which build files make a folder a module, and how a written command is taken apart again. [[JvmTests]] uses them to build and merge Gradle and Maven commands.

## Source

- `crates/cl-wiki/src/testmap/jvm.rs` — module `cl_wiki::testmap::jvm`

## How it works

`is_jvm_test` accepts a method whose annotation, with its package prefix cut off, is one of `Test`, `ParameterizedTest`, `RepeatedTest`, `TestFactory` or `TestTemplate`. It also accepts a class that extends a Kotest spec style, because Kotest tests are written in the constructor and have no annotation. `JVM_BUILD_FILES` names `build.gradle`, `build.gradle.kts` and `pom.xml`: the nearest folder above a file that holds one is its module.

`split_jvm_command` reverses what `JvmTests::command` wrote. A command with ` --tests "` is Gradle and yields the class list. One with ` -Dtest=` is Maven. Anything else is a whole-module run, `None`. `commands` in [[JvmTests]] uses the parts to merge many files into one run. More than `MAX_JVM_CLASSES` classes makes the run whole.

## Items

- `const MAX_JVM_CLASSES: usize` — more test classes than this in one module and the module's tests run whole: a list of names would be longer than the run it saves.
- `const JVM_BUILD_FILES: [&str; 3]` — the build files that make a folder a Java or Kotlin module.
- `const JVM_TEST_ANNOTATIONS: [&str; 5]` — annotations that make a method a test: JUnit 4 and 5, TestNG and `kotlin.test` all call theirs `Test`, and JUnit 5 adds the parameterized, repeated, factory and template forms.
- `fn is_jvm_test(symbol: &Symbol) -> bool` — A test: a method with one of the annotations (as written: `Test`, `org.junit.Test`), or a class that extends one of Kotest's spec styles, whose tests are written in its constructor and carry no annotation.
- [[JvmTests]] — Java and Kotlin tests, run by Gradle or Maven.
- `fn split_jvm_command(command: &str) -> (String, Option<Vec<String>>, bool)` — the parts of a command `JvmTests::command` wrote: what runs the module, and the classes it is filtered to (`None` for the whole module).

## Depends on

- [[Kotlin Module]] — uses `KOTEST_ATTR`
- [[Symbol]] — uses `Symbol`

## Used by

- [[JvmTests]] — from `classes`, `commands`, `gradle`, `maven`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The Java and Kotlin tests of the map use a fixture with Gradle and Maven builds, Kotlin and Java side by side, and a Kotest spec. They hold what counts as a test: methods with a test annotation of JUnit or `kotlin.test`, in either language, and a Kotest spec class, while a helper method is not one. They hold that a nested class with tests is covered by the outer class's filter, and that too many test classes in one module make the module run whole. Commands of several files in one module fold into one run, which shows that `split_jvm_command` reads back what the command writer wrote. A shared test checks that the map from a scan equals the map from the index, on this fixture too.

The tests about near tests and unit tests in files of their own use other languages, so they add nothing here.

Unprotected: annotation names are compared without their package, and no test uses a custom annotation named `Test`.

## Gotchas

- Annotation names are compared after dropping the package, so a custom annotation named `Test` counts.
- `split_jvm_command` depends on the exact flag text that [[JvmTests]] writes.

## See also

- [[_index]]
- [[cl-wiki]]
