---
tags: [core, cw-core, module]
---

# Proposal Review Module

> How the wiki's proposal queue is reviewed.

## What it does

A proposal is a change to a note its owner edited by hand, and it waits for a decision. One small text file in the data directory says who makes that decision. `codewiki hook session-start`, the backend and the desktop app read it; the app changes it. A file that is missing, cannot be read or cannot be understood means `Mode::Ask`, so a damaged file never turns approval on.

## Source

- `crates/cw-core/src/proposal_review.rs` — module `cw_core::proposal_review`

## How it works

1. `AppView::show_page` and `AppView::reload_proposal_review` in [[codewiki-app]], and 3 more, call `load`. `load` calls `load_in`, then `data_dir` in [[Paths Module]].
2. `session_start_hook` in [[Hook Module]] and `approve_everything` in [[Repos Module (api)]] call `load_in`. `load_in` calls `file`, then `Mode::parse`. `Mode::parse` calls `Mode::as_str`.
3. `AppView::run_agent_settings_action` in [[codewiki-app]] calls `save`. `save` calls `save_in`, then `data_dir` in [[Paths Module]]. `save_in` calls `file`, then `Error::io` in [[Error]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub const FILE: &str` — name of the file inside the data directory that holds the `Mode`.
- `pub const APPROVE_ALL_BY: &str` — what `decided_by` says of a proposal that `Mode::ApproveAll` approved.
- `pub enum Mode` — who decides the proposals that wait.
- `pub fn file(data_dir: &Path) -> PathBuf` — path of the mode file.
- `pub fn load() -> Mode` — the mode saved in the default data directory (`crate::paths::data_dir`).
- `pub fn save(mode: Mode) -> Result<()>` — save `mode` in the default data directory.
- `pub fn load_in(data_dir: &Path) -> Mode` — the mode saved in `data_dir`. A missing file, one that cannot be read and one that names no mode all mean `Mode::Ask`.
- `pub fn save_in(data_dir: &Path, mode: Mode) -> Result<()>` — save `mode` in `data_dir`, through a draft so a reader never sees half a file. Creates the data directory when it is missing.

## Depends on

- [[Error Module]] — uses `Result`
- [[Paths Module]] — uses `data_dir`
- [[Error]] — uses `io`

## Used by

- [[codewiki-mcp]] — from `a_decision_goes_to_the_review_route_on_one_line`, `a_proposal_that_deletes_notes_is_never_approved_by_a_reviewer`, `a_reviewer_may_decide_only_while_auto_review_is_on`, `decide_proposal`
- [[Settings Pages Module]] — from `Fixture`, `Model`, `ReviewStep`, `proposal_review_card`
- [[cw-server]] — from `an_agent_submission_that_waits_is_not_marked_approved`, `approve_everything_approves_what_an_agent_proposes`, `approve_everything_approves_what_an_update_queues`, `without_approve_everything_an_update_leaves_the_proposal_waiting`
- [[codewiki-app]] — from `reload_proposal_review`, `run_agent_settings_action`, `show_page`
- [[Update Module (commands)]] — from `approve_everything`, `run`
- [[Review Module]] — from `State`, `approve_all_notice`
- [[Settings View Module]] — from `State`, `new`
- [[codewiki]] — from `approve_everything_approves_what_an_update_queues`

## Tested by

8 tests inline in `crates/cw-core/src/proposal_review.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/proposals_cli.rs`
- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/proposals.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`

```sh
cargo test -p cw-core --lib proposal_review::
cargo test -p codewiki --test proposals_cli
cargo test -p cw-server --test api
cargo test -p cw-wiki --test briefing
```

## See also

- [[_index]]
- [[cw-core]]
