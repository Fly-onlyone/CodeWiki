---
tags: [moc, core, cl-wiki]
---

# Core / cl-wiki — Map of Content

> Notes for `cl-wiki`: 57 concepts.

## Notes

- [[Agentdocs Module]] — keeps a compact project briefing inside `CLAUDE.md` and `AGENTS.md`.
- [[Analyze Module]] — graph metrics for a scanned repository.
- [[Backstage Module]] — behind the scenes: the folders of the wiki about code that is no part of the product.
- [[Briefing Module]] — the briefing a coding agent is given when it starts a session.
- [[Ci Module]] — findings for continuous integration, as text, SARIF or JUnit.
- [[cl-wiki]] — concept selection and wiki generation pipeline for CodeLore.
- [[Commands Module]] — the commands that build, check and test a repository, read off its build files, each with what it does.
- [[Contracts Module]] — HTTP contracts: the endpoints a repository provides and the ones it calls.
- [[Counts]] — how many notes wait for an agent.
- [[Coverage Module]] — test coverage imported from LCOV (`lcov.info`) and Cobertura XML reports.
- [[Decisions Module]] — decision records and the "why" query.
- [[Doctext Module]] — from a doc comment to text that may stand in a note.
- [[Explanations Module]] — explanations: what a coding agent writes into a note, and how.
- [[Filemap Module]] — the file-level map: units and folders for source files of a language CodeLore has no parser for.
- [[Generate Module]] — the generation pipeline: scan, plan, freeze names, render, lint, write.
- [[Git]] — what git knows about a repository, each answer asked for once and only when a note needs it: most syncs remove nothing.
- [[Git Module]] — minimal git access through the `git` command line.
- [[Gitintel Module]] — Git intelligence: what history says about each file.
- [[Gone Module]] — notes whose subject is gone from the repository: which of them leave the vault in a sync, which stay, and why.
- [[Health Module]] — code health: dead code, documentation drift and per-file health scores.
- [[Label]] — what a command does.
- [[Level]] — `Level` enum defined in `cl_wiki::level` with 2 methods.
- [[Level Module]] — severity of a finding, shared by the analyses and the CI report.
- [[Literal]] — one string literal.
- [[Machine]] — reads the files a build on this machine left behind: the sources cargo unpacked into its registry cache, and `node_modules`.
- [[Manifests Module]] — what a repository's build files say about a package from outside it: the version asked for, the version locked, the features turned on, and what the package is.
- [[Opening Module]] — the sentence under a note's title, taken from its explanation.
- [[Plan Module]] — concept selection: decide which notes a repository gets.
- [[Planned]] — `Planned` struct defined in `cl_wiki::plan`.
- [[Pm Module]] — the commands of a JavaScript or TypeScript package, written for its package manager (`npm`, `pnpm`, `yarn` or `bun`; see `cl_parse::jsbuild` for how the manager is found).
- [[Query Module]] — Read-side queries served to the app and to agents.
- [[Refactor Module]] — refactoring plan: suggestions derived from facts the index already holds.
- [[Render Module]] — rendering of planned notes into Markdown in the vault's house style.
- [[RenderCtx]] — `RenderCtx` struct defined in `cl_wiki::render` with 11 methods.
- [[Repo]] — lookup tables over the scanned facts.
- [[Report]] — `Report` struct defined in `cl_wiki::generate` with 2 methods.
- [[Run]] — one pass that brings the stored vectors of some kinds in line with their documents, a batch at a time.
- [[Rustscan Module]] — A light lexical scan of Rust source, shared by the test map and the security rules.
- [[Scanned]] — `Scanned` struct defined in `cl_wiki::rustscan` with 7 methods.
- [[Security Module]] — security pattern findings for Rust source.
- [[Semantic Module]] — semantic search: embeds search documents and blends vector matches with full-text matches.
- [[Service Module]] — High-level operations shared by the CLI, the server and the MCP tools.
- [[Slot]] — the place that holds the embedder in use.
- [[Suites Module]] — suites: the groups of test files that get a note of their own.
- [[Tally]] — files, lines, folders and languages of a set of source files.
- [[TestFn]] — A `#[test]`-like function found in a file.
- [[TestKind]] — where a test is written.
- [[Testmap Module]] — test map: which tests exist, what they exercise, and which to run after a change.
- [[Tests of cl-wiki]] — tests of the `cl-wiki` crate in `crates/cl-wiki/tests`: 18 files, 83 tests.
- [[Tests of cl-wiki (explanations.rs)]] — tests of the `cl-wiki` crate in `crates/cl-wiki/tests/explanations.rs` and the files it holds as modules: 6 files, 42 tests.
- [[Tests of cl-wiki (pipeline.rs)]] — tests of the `cl-wiki` crate in `crates/cl-wiki/tests/pipeline.rs` and the files it holds as modules: 12 files, 156 tests.
- [[Unit]] — one top-level part of the repository.
- [[Units]] — every unit of a repository and the lookup from code to unit.
- [[Units Module]] — units: the top-level parts of a repository, each with its own folder under `01-Core`.
- [[Words Module]] — the small words a note is written with: names in title case, counts with their noun, lists joined with "and".
- [[Workflows Module]] — the GitHub Actions workflows of a repository as the planner and the renderer share them: which local actions and reusable workflows each one uses, the command lines of its steps, and the units and files those commands point at.
- [[Zones Module]] — the folders of the vault, one for each kind of note, and the rule that limits how many notes of a kind the planner keeps.

## Folders

- [[01-Core/cl-wiki/briefing/_index|briefing]] — 3 notes
- [[01-Core/cl-wiki/explanations/_index|explanations]] — 1 notes
- [[01-Core/cl-wiki/generate/_index|generate]] — 4 notes
- [[01-Core/cl-wiki/plan/_index|plan]] — 1 notes
- [[01-Core/cl-wiki/render/_index|render]] — 5 notes
- [[01-Core/cl-wiki/testmap/_index|testmap]] — 9 notes
- [[01-Core/cl-wiki/units/_index|units]] — 5 notes

## See also

- [[_HOME]]
- [[01-Core/_index|Core]]
