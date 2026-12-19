---
tags: [pattern]
---

# Implementing TestLanguage Pattern

> Add a new `TestLanguage` by implementing the trait; 7 types already follow this shape.

## When to apply

When adding a type that must act as a `TestLanguage`. Existing implementations: `RustTests`, [[CTests]], `CSharpTests`, `GoTests`, `JsTests`, [[JvmTests]], and [[PythonTests]].

## The pattern

```rust
impl TestLanguage for NewType {
    fn command(&self, env: &Env, path: &str, kind: TestKind, tests: &[TestCase]) -> String {
        todo!()
    }
    fn commands(&self, files: &[&ImpactedTestFile]) -> Vec<String> {
        todo!()
    }
    fn covers(&self, language: Language) -> bool {
        todo!()
    }
    fn is_test_file(&self, env: &Env, path: &str) -> bool {
        todo!()
    }
    fn language(&self) -> Language {
        todo!()
    }
    fn tests(&self, env: &Env, path: &str, text: &str) -> Vec<TestCase> {
        todo!()
    }
}
```

## Why

Between languages only two things differ: what a test is, and the command that runs one. Everything else about the test map is reachability over the dependency graph, which is the same for all. The trait keeps those two things in one small place per language. A new language is one type plus one entry in the `LANGUAGES` list. The reachability (`TestReach`, the walk of `impacted_tests`), the report, the MCP tool and the app need no change, as the comment on `LANGUAGES` says. Java and Kotlin share one entry through `covers`, because one Gradle or Maven command runs the tests of both.

A rule that links a whole group of files to their tests, such as Go's "a test file runs for every file of its package", is not a trait method either. It is a `Groups` relation that the language's helper fills in, and the shared walk expands it in one step.

## Don't

- Don't add language checks to the reachability code. Put them in the trait methods.
- Don't forget the entry in `LANGUAGES`. A type that is not listed is never asked, and its array length must change with it.
- Don't return a made-up command. `command` should give an empty string when none can be derived.
- Don't count a source file that merely calls a test function as a test file. `is_test_file` is for test code kept apart from the code it tests.
- Don't rely on the default `commands` when the runner takes several files in one run. Override it to fold them.
- Don't write a package-wide rule as one edge from every source file to every test file. That grows with files times tests; add a group instead.

## See also

- [[_index]]
- [[Testmap Module]]
