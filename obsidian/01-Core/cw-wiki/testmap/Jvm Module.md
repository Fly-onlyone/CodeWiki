---
tags: [core, cw-wiki, module]
---

# Jvm Module

> Java and Kotlin tests: annotated test methods and Kotest specs, run by Gradle or Maven in the module that owns the file.

## Source

- `crates/cw-wiki/src/testmap/jvm.rs` — module `cw_wiki::testmap::jvm`

## How it works

1. `JvmTests::classes` in [[JvmTests]] calls `is_jvm_test`.
2. `JvmTests::commands` in [[JvmTests]] calls `split_jvm_command`.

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

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## See also

- [[_index]]
- [[cw-wiki]]
