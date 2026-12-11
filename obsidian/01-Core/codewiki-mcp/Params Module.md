---
tags: [core, codewiki-mcp, module]
---

# Params Module

> The arguments of the tools.

## What it does

Their field names and doc comments are the JSON schema an agent reads.

## Source

- `crates/codewiki-mcp/src/params.rs` — module `codewiki_mcp::params`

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

- [[codewiki-mcp]] — from `a_decision_goes_to_the_review_route_on_one_line`, `close_it`, `close_project`, `cross_project_tools_leave_out_kept_and_holding_repos`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-mcp]]
