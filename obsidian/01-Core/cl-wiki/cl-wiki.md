---
tags: [core, cl-wiki]
---

# cl-wiki

> Concept selection and wiki generation pipeline for CodeLore.

## What it does

The crate that turns a scanned repository into a wiki, and answers questions about it afterwards. It decides which notes a repository gets, renders them in the vault's house style, and holds the read-side queries that the app, the server and the MCP tools share. It also holds the analyses that sit on top of the index: health, hotspots, security findings, test map, coverage, contracts and decisions.

## Source

- `crates/cl-wiki/Cargo.toml` — package manifest
- `crates/cl-wiki/src/lib.rs` — crate root

## How it works

The crate root only lists modules and re-exports a few names: `analyze`, `dependency_graph`, `generate`, `generate_with`, `Report`, `KeptGone`, `LintRuleCount`, `Moved`, `TEMPLATE_VERSION`, `Plan`, `Planned`, `Repo` and `Subject`. The work falls into groups.

- Generation: [[Plan Module]] picks the notes, [[Units Module]] names the top-level parts, [[Render Module]] writes Markdown, and [[Generate Module]] runs the whole pipeline: scan, plan, freeze names, render, lint, write. `Gone Module` decides what happens to notes whose subject is gone.
- Shared helpers: [[Words Module]] holds the word helpers and the rules that make names safe in a note. [[Zones Module]] holds the vault folders and the `cut` rule for note limits.
- Source facts: [[Filemap Module]] maps files of languages with no parser, [[Manifests Module]] reads build files, [[Pm Module]] writes package commands, [[Commands Module]] reads the build and test commands, and [[Git Module]] runs `git`.
- Tests: [[Testmap Module]] finds which tests reach which files, [[Suites Module]] groups test files into suites, and the test notes in the render module write the suite notes, the Testing note and the `Tested by` sections.
- CI: [[Workflows Module]] reads the GitHub Actions workflow files, and the CI part of the render module writes a note for each workflow and the guide from push to release.
- Agent explanations: [[Explanations Module]] is the only way a coding agent writes into a note. [[Doctext Module]] cleans doc comments.
- Questions: [[Query Module]], [[Semantic Module]] and [[Service Module]] answer from the index.
- Analyses: [[Analyze Module]], [[Gitintel Module]], [[Health Module]], [[Security Module]], [[Coverage Module]], [[Contracts Module]], [[Refactor Module]] and [[Decisions Module]].
- Output for tools: [[Briefing Module]], [[Agentdocs Module]] and [[Ci Module]], which is the findings report, not the CI notes above.

The crate builds on the embedding, illustration, core, graph, index, parse and vault crates, plus `serde`, `serde_json` and `log`.

## Items

Modules:

- [[Agentdocs Module]] — keeps a compact project briefing inside `CLAUDE.md` and `AGENTS.md`.
- [[Analyze Module]] — graph metrics for a scanned repository.
- [[Backstage Module]] — behind the scenes: the folders of the wiki about code that is no part of the product.
- [[Briefing Module]] — the briefing a coding agent is given when it starts a session.
- [[Ci Module]] — findings for continuous integration, as text, SARIF or JUnit.
- [[Commands Module]] — the commands that build, check and test a repository, read off its build files, each with what it does.
- [[Contracts Module]] — HTTP contracts: the endpoints a repository provides and the ones it calls.
- [[Coverage Module]] — test coverage imported from LCOV (`lcov.info`) and Cobertura XML reports.
- [[Decisions Module]] — decision records and the "why" query.
- [[Doctext Module]] — from a doc comment to text that may stand in a note.
- [[Explanations Module]] — explanations: what a coding agent writes into a note, and how.
- [[Filemap Module]] — the file-level map: units and folders for source files of a language CodeLore has no parser for.
- [[Generate Module]] — the generation pipeline: scan, plan, freeze names, render, lint, write.
- [[Git Module]] — minimal git access through the `git` command line.
- [[Gitintel Module]] — Git intelligence: what history says about each file.
- [[Gone Module]] — notes whose subject is gone from the repository: which of them leave the vault in a sync, which stay, and why.
- [[Health Module]] — code health: dead code, documentation drift and per-file health scores.
- [[Level Module]] — severity of a finding, shared by the analyses and the CI report.
- [[Manifests Module]] — what a repository's build files say about a package from outside it: the version asked for, the version locked, the features turned on, and what the package is.
- [[Opening Module]] — the sentence under a note's title, taken from its explanation.
- [[Plan Module]] — concept selection: decide which notes a repository gets.
- [[Pm Module]] — the commands of a JavaScript or TypeScript package, written for its package manager (`npm`, `pnpm`, `yarn` or `bun`; see `cl_parse::jsbuild` for how the manager is found).
- [[Query Module]] — Read-side queries served to the app and to agents.
- [[Refactor Module]] — refactoring plan: suggestions derived from facts the index already holds.
- [[Render Module]] — rendering of planned notes into Markdown in the vault's house style.
- [[Rustscan Module]] — A light lexical scan of Rust source, shared by the test map and the security rules.
- [[Security Module]] — security pattern findings for Rust source.
- [[Semantic Module]] — semantic search: embeds search documents and blends vector matches with full-text matches.
- [[Service Module]] — High-level operations shared by the CLI, the server and the MCP tools.
- [[Suites Module]] — suites: the groups of test files that get a note of their own.
- [[Testmap Module]] — test map: which tests exist, what they exercise, and which to run after a change.
- [[Units Module]] — units: the top-level parts of a repository, each with its own folder under `01-Core`.
- [[Words Module]] — the small words a note is written with: names in title case, counts with their noun, lists joined with "and".
- [[Workflows Module]] — the GitHub Actions workflows of a repository as the planner and the renderer share them: which local actions and reusable workflows each one uses, the command lines of its steps, and the units and files those commands point at.
- [[Zones Module]] — the folders of the vault, one for each kind of note, and the rule that limits how many notes of a kind the planner keeps.

Defined at the crate root:

- `pub(crate) const MAX_LISTED: usize` — items a list names before it counts the rest: a list in a note, and the nearest test files of the test map.

## Depends on

- [[Render Module]] — uses `Doc`, `HandZone`, `MAX_HAND_NOTES`, `MAX_MANIFESTS`
- [[Generate Module]] — uses `CARRIED`, `Links`, `MOVED`, `NoteInput`
- [[Workflows Module]] — uses `MAX_JOBS_LISTED`, `MAX_NAMES_LISTED`, `MAX_STEPS_LISTED`, `Target`
- [[Test Notes Module]] — uses `MAX_PROTECTED`, `MAX_TEST_NAMES`, `MAX_UNIT_FILES`, `MAX_UNREACHED`
- [[Ci Module (render)]] — uses `label_words`, `list_and`, `list_with`, `node_label`
- [[RenderCtx]] — uses `composition`, `dep_bullets`, `entry_label`, `link`
- [[Filemap Module]] — uses `MAX_FILES_LISTED`, `folder_summary`, `home_summary`, `mixed_sentence`
- [[Words Module]] — uses `count`, `join_and`, `one_line`, `path_span`

## Used by

- [[Integration Module]] — from `cpp_skeleton`, `csharp_skeleton`, `kotlin_skeleton`, `pattern_skeleton`
- [[RenderCtx]] — from `dep_bullets`, `new`, `render`
- [[Testmap Module]] — from `map_of`, `nearest`
- [[Generate Module]] — from `generate_with`
- [[Discover Module]] — from `discover`

## Tested by

136 tests inline in the crate's source files, and 120 in test files beside them.

- [[Tests of cl-wiki]]
- [[Tests of cl-wiki (explanations.rs)]]
- [[Tests of cl-wiki (pipeline.rs)]]

```sh
cargo test -p cl-wiki
```

## What the tests protect

The crate's tests are mostly end to end: each builds a small fixture repository in a temporary folder, often with real git history, and calls one engine function. The suite notes give the full list; in short they hold these promises of the crate.

- The agents' queue and submissions: what waits and in which order, how a submission is woven into a note, which faults refuse it (including the rules for test and CI notes), what a submit remembers about the files it was written from, and that an owner-edited note gets a proposal.
- The test map: which test files reach which source files, in each supported language, the command that runs them, and the tests a change can break.
- The session briefing and the end-of-turn order, including when a sync is ordered.
- Git facts, health, hotspots, blast radius, change risk, coverage import, contracts, decisions, refactoring suggestions, security findings and the agent documents the wiki writes.
- The whole pipeline: generating a wiki, updating it, the report with its lint breakdown, moving notes with their subject, keeping explanations, notes for unparsed languages, and the notes about tests and workflows (in the large pipeline file with its own suite note).

Left unprotected: no test runs the commands the test map writes, so a command can be well formed and still fail in a real toolchain. The crate root's re-exports and the order of the groups have no test of their own. Server and app behaviour on top of this crate is tested in their own crates.

## Gotchas

- `commands`, `gone`, `level`, `rustscan`, `words` and `workflows` are private modules. Use them through the public modules that wrap them. `zones` is public. `explain`, `ci` and `test_notes` are not modules of the crate root: they are private children of `render`.
- `TEMPLATE_VERSION` is exported from `generate`. A change to how notes are laid out is tied to it, so check it when you change a template. It is 4: version 4 renamed the product in the notes from CodeWiki to CodeLore.
- `KeptGone`, `LintRuleCount` and `Moved` are re-exported so callers can read what a sync did with notes whose code is gone or moved, and which lint rules warned. They are part of `Report`. `Report` also lists the explained notes now behind the code, keeps those their owner edited apart (`behind_edited`) because no agent's queue lists them, and carries a `summary` of sentences that the command line, the MCP tool and the app all print.
- The manifest gives the two sibling crates `cl-embed` and `cl-illustrate` an explicit version next to their path, while the other workspace crates have a path only. When the workspace version changes, change those two numbers too, or a release build that resolves them by version breaks.
- `cl-illustrate` is listed twice: once as a normal dependency with a version, and once under `[dev-dependencies]` with a path only. Tests use the second entry, so it needs no version bump.
- `serde` is built with the `rc` feature. The test map keeps one list of paths for many files as a shared `Arc` slice and still saves it as JSON, which needs that feature.
- A sync logs where its time went: `reindex` and `generate_with` each end with one Info line of stage times. `scripts/sync-scale.ps1` reads them by their wording.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
