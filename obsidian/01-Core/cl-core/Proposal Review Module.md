---
tags: [core, cl-core, module]
---

# Proposal Review Module

> How the wiki's proposal queue is reviewed.

## What it does

When a person edits a wiki note by hand, CodeLore does not overwrite it. It queues its own change as a proposal that waits for a decision. This module holds the single setting that says who decides: a person (`Ask`), a reviewing coding agent (`Auto`), or the backend itself as soon as a proposal is made (`ApproveAll`). The desktop app changes the setting. The session-start hook, the backend and `codelore update` read it.

## Source

- `crates/cl-core/src/proposal_review.rs` — module `cl_core::proposal_review`

## How it works

The setting is one word in `proposal-review.txt` in the data folder: `ask`, `auto` or `all`, in any case and with blanks around. `Mode::parse` reads it, `as_str` writes it. `load_in` reads a folder's file and returns `Ask` for a missing file, an unreadable one, binary bytes, or any other word, so a damaged file can never switch approval on. `load` and `save` use the default data folder. `save_in` creates the folder if needed and writes through a draft file renamed over the real one.

The readers act on the mode. The session-start hook only reads its input when auto review is on, and the briefing then orders a review only for a fresh plain session (not plan mode, not a linked worktree) and only for proposals no reviewer has held. `codelore update` and the backend approve waiting proposals in approve-everything mode right after an update, and mark them as decided by `APPROVE_ALL_BY`. In `Auto` mode a reviewing agent approves only what it can check, never rejects, and always holds a proposal that retires notes.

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

- [[Settings Pages Module]] — from `Fixture`, `Model`, `ReviewStep`, `proposal_review_card`
- [[codelore-mcp]] — from `a_decision_goes_to_the_review_route_on_one_line`, `a_proposal_that_deletes_notes_is_never_approved_by_a_reviewer`, `a_reviewer_may_decide_only_while_auto_review_is_on`, `decide_proposal`
- [[cl-server]] — from `an_agent_submission_that_waits_is_not_marked_approved`, `approve_everything_approves_what_an_agent_proposes`, `approve_everything_approves_what_an_update_queues`, `without_approve_everything_an_update_leaves_the_proposal_waiting`
- [[codelore-app]] — from `reload_proposal_review`, `run_agent_settings_action`, `show_page`, `take_proposal_counts`
- [[Review Module]] — from `State`, `applied_at_once`, `approve_all_notice`
- [[Update Module (commands)]] — from `approve_everything`, `run`
- [[Settings View Module]] — from `State`, `new`
- [[codelore]] — from `approve_everything_approves_what_an_update_queues`

## Tested by

8 tests inline in `crates/cl-core/src/proposal_review.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/proposals.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`
- [[Tests of codelore]] — `crates/codelore/tests/proposals_cli.rs`

```sh
cargo test -p cl-core --lib proposal_review::
cargo test -p cl-server --test api
cargo test -p cl-wiki --test briefing
cargo test -p codelore --test proposals_cli
```

## What the tests protect

The unit tests in the module guard the parsing and the safe default: every word in any case maps to its mode, anything else, a missing file, a folder in the file's place and non-text bytes all mean `Ask`, saved modes read back, and a missing folder is created without leaving a draft.

The command line and server tests guard the behaviour built on it: an update queues a proposal for a hand-edited note and `approve` applies it, `reject` leaves the note as its owner wrote it, approve everything approves what an update or an agent proposes and records `approve everything` as the decider, and under `Ask` or `Auto` the proposal keeps waiting and an agent's submission is not marked approved. A retire proposal deletes its notes except those kept, and the help text says so.

The briefing tests in `crates/cl-wiki/tests/briefing.rs` pass the mode to `review_for` and check that only `Auto`, in a fresh plain session outside a linked worktree, orders a review, and that `Ask` and `ApproveAll` order none.

Nothing tests the app's settings page writing the mode, or the `Auto` path end to end with a real reviewer.

## Gotchas

- `ApproveAll` approves proposals that retire (delete) notes too. Nobody looks at what changes, so it is dangerous.
- The hook approves nothing itself; `Auto` only changes what the session-start briefing orders an agent to do.
- Decisions made under `ApproveAll` are recorded with the text `approve everything`, so they can be told from a person's.
- A word with a typo, such as `autoo`, silently means `Ask`.

## See also

- [[_index]]
- [[cl-core]]
