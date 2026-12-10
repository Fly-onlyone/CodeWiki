---
tags: [moc, core, testmap]
---

# Core / cw-wiki / testmap — Map of Content

> Notes for `testmap`: 9 concepts.

## Notes

- [[C Module (testmap)]] — C and C++ tests: the test macros the parser recorded (`TEST`, `TEST_CASE`, `BOOST_AUTO_TEST_CASE`) and what CMake registers with CTest, run by the test executable or by `ctest`.
- [[Csharp Module (testmap)]] — C# tests: the methods that carry a test framework's attribute, run by `dotnet test` on the project nearest above the file, narrowed to the file's test classes under VSTest.
- [[CTests]] — `CTests` struct defined in `cw_wiki::testmap::c` with 11 methods.
- [[Go Module (testmap)]] — go tests: the test, fuzz, example and benchmark functions of the `_test.go` files, run by `go test` on their package from the module's folder.
- [[Js Module]] — TypeScript and JavaScript tests: vitest, jest, mocha, Playwright, ava, `node --test` and `bun test`.
- [[Jvm Module]] — Java and Kotlin tests: annotated test methods and Kotest specs, run by Gradle or Maven in the module that owns the file.
- [[JvmTests]] — Java and Kotlin tests, run by Gradle or Maven.
- [[Python Module (testmap)]] — Python tests: pytest, and unittest where a project names no pytest.
- [[PythonTests]] — `PythonTests` struct defined in `cw_wiki::testmap::python` with 8 methods.

## See also

- [[_HOME]]
- [[01-Core/cw-wiki/_index|cw-wiki]]
