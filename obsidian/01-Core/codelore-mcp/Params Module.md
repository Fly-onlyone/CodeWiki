---
tags: [core, codelore-mcp, module]
---

# Params Module

> The arguments of the tools.

## What it does

This module defines the argument of every MCP tool as a struct. An agent never sees Rust: it sees the JSON schema made from these structs, so each field name and doc comment is text the agent reads. The module is therefore also the tools' public contract.

## Source

- `crates/codelore-mcp/src/params.rs` — module `codelore_mcp::params`

## How it works

Each struct derives `Deserialize` to read the agent's JSON, and `schemars::JsonSchema` to publish the schema. Almost all of them carry an optional `repo`, which defaults to the directory the agent runs in. Optional fields use `serde(default)`, so a call may leave them out.

The groups are: code questions (`ContextParams`, `SymbolParams`, `SearchParams`, `AnswerParams`, `PathParams`), file and change risk (`FileParams`, [[ChangeParams]], `CoverageParams`, `SecurityParams`, `PlanParams`, `ContractsParams`), wiki reading (`NoteParams`), wiki writing (`WaitingParams`, `BriefParams`, `SubmitParams` with [[WrittenSection]] and [[WrittenPicture]]), proposal review (`ProposalsParams`, `DecideParams`), and project list (`CloseParam`). [[RepoParam]] is for tools that need only a repository.

## Items

- [[RepoParam]] — struct
- `pub(crate) struct CloseParam` — internal struct; used by `Bridge::close_project`.
- `pub(crate) struct ContextParams` — internal struct; used by `Bridge::get_context`, `Bridge::get_why`.
- `pub(crate) struct SymbolParams` — internal struct; used by `Bridge::get_symbol`.
- `pub(crate) struct SearchParams` — internal struct; used by `Bridge::search_codebase`.
- `pub(crate) struct AnswerParams` — internal struct; used by `Bridge::get_answer`.
- `pub(crate) struct PathParams` — internal struct; used by `Bridge::get_dependency_path`.
- `pub(crate) struct NoteParams` — internal struct; used by `Bridge::read_note`.
- `pub(crate) struct FileParams` — internal struct; used by `Bridge::get_blast_radius`, `Bridge::get_risk`.
- [[ChangeParams]] — struct
- `pub(crate) struct CoverageParams` — internal struct; used by `Bridge::get_coverage`.
- `pub(crate) struct SecurityParams` — internal struct; used by `Bridge::get_security_findings`.
- `pub(crate) struct PlanParams` — internal struct; used by `Bridge::get_refactoring_plan`.
- `pub(crate) struct ContractsParams` — internal struct; used by `Bridge::get_contracts`.
- `pub(crate) struct WaitingParams` — internal struct; used by `Bridge::list_waiting_notes`.
- `pub(crate) struct BriefParams` — internal struct; used by `Bridge::get_note_brief`.
- [[WrittenSection]] — struct
- [[WrittenPicture]] — struct
- `pub(crate) struct ProposalsParams` — internal struct; used by `Bridge::get_proposals`.
- `pub(crate) struct DecideParams` — internal struct; used by `Bridge::decide_proposal`.

And 1 more item.

## Depends on

- [[WrittenPicture]] — uses `WrittenPicture`
- [[WrittenSection]] — uses `WrittenSection`

## Used by

- [[codelore-mcp]] — from `close_project`, `decide_proposal`, `get_answer`, `get_blast_radius`

## Tested by

- `crates/codelore-mcp/src/tests/projects.rs`
- `crates/codelore-mcp/src/tests/review.rs`
- `crates/codelore-mcp/src/tests/screen.rs`

```sh
cargo test -p codelore-mcp tests::projects::
cargo test -p codelore-mcp tests::review::
cargo test -p codelore-mcp tests::screen::
```

## What the tests protect

The tests build some argument structs in code and pass them to the tools, so they protect how the tools treat the values. A missing `repo` means the folder the agent runs in, except for closing a project, where a missing or blank value is refused. The contracts tool can match every visible repository at once. A proposal decision puts the model name and the reason on one line, and the tools list proposals or read one.

They do not protect the contract the agent sees. No test reads a JSON payload into these structs, and none checks the published schema, its field names or its doc comments. A renamed field or a lost default would go unnoticed here. The structs for code questions, file risk, note writing and several others are built by none of these tests.

## Gotchas

- Editing a doc comment changes what agents are told, even if no code changes.
- `CloseParam` keeps `repo` optional in the type, but its text says it is required: the tool refuses without it, since the folder the agent runs in would be added again by its next call.
- `DecideParams` requires `model`, and says `reason` is needed for a hold; the struct itself does not enforce that.

## See also

- [[_index]]
- [[codelore-mcp]]
