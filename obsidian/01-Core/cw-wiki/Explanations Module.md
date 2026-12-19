---
tags: [core, cw-wiki, module]
---

# Explanations Module

> Explanations: what a coding agent writes into a note, and how.

## What it does

Rules write every note from the code, so they state facts and cannot say what a thing is for. A coding agent can, because it reads the code. This module is the agent's only way in. It lists the notes that wait, hands the agent one note with its limits, takes back the sections the agent wrote, and decides what happens to the review proposals that follow.

The agent never sends a whole note, only its own sections, so it cannot change a fact. A note its owner edited is never written; the agent's text is filed as a proposal for the owner instead.

## Source

- `crates/cw-wiki/src/explanations.rs` — module `cw_wiki::explanations`

## How it works

`waits` is the one rule of the queue. A note waits when its kind can be explained, it was not kept after its subject went, and nobody edited it. It waits for one of three reasons (`Why`): never explained, possibly behind the code, or current but lacking the tests section. A sync counts by the same rule. `queue` lists them (behind first, then never explained, then incomplete), filters by folder and source files, drops notes that another agent holds, and cuts to the limit (1 through `MAX_LIMIT`).

`brief` returns the note text, the agent's sections, the files to read, the limits, and a `base`: the body hash of the note as it is now.

`submit` (see [[Submit Module]]) checks in order:

- The note file must exist, `base` must equal the hash of the current text, and no source file may have changed since the last sync. Otherwise the answer is `SyncFirst` or `Changed`.
- Each section must be one the agent owns, sent once, non-empty and within the word limit.
- The woven note must pass the strict linter, ignoring faults it already had.
- Pictures must name an owned section and pass `cw_illustrate::review`.

If all pass, the text is woven in and `record` stores who explained it, the pictures and the hashes of the sources and files named in `read`. Sections not sent keep their earlier file hashes, so a note whose kept sections stand on a changed file stays behind. If the record or the metadata cannot be saved, the note, its pictures and the metadata are put back and the call fails. A note edited by its owner is not written: `create_agent` files a proposal, and the outcome is `Proposed`.

An approved agent proposal restores the owner's body hash, so the note stays the owner's.

## Items

- `pub const MAX_LIMIT: usize` — notes a queue lists at most. An agent writes a note at a time, and each costs its user's allowance.
- [[Counts]] — how many notes wait for an agent.
- `pub enum Why` — why a note waits.
- `pub struct Waiting` — one note of the queue.
- `pub fn waiting_counts(root: &Path) -> Result<Counts>` — how many notes of the repository at `root` wait for an agent.
- `pub fn queue(root: &Path, scope: &Scope) -> Result<Queue>` — the notes that wait for an agent, as far as `scope` asks. Notes another agent holds are left out before the limit applies.
- `pub fn every(root: &Path, claimed: &[String]) -> Result<Queue>` — every waiting note, with no limit and no filter, in queue order. Notes in `claimed` are marked.
- `pub fn brief(root: &Path, path_or_name: &str) -> Result<Brief>` — what an agent needs to explain the note at vault path or name `path_or_name`.
- `pub struct Written` — the text an agent wrote for one section.
- `pub struct Submission` — what an agent sends for one note.
- `pub enum Outcome` — what became of a submission. Each is an answer, not an error: an agent acts on every one of them.
- `pub fn approve_keeping(root: &Path, id: &str, keep: &[String]) -> Result<proposal::Proposal>` — `approve`, for a retire proposal with some of its notes left out: `keep` holds the vault paths of the notes that stay, as history. The others are deleted where git holds them (`crate::gone`). Any other proposal is about one note and takes no `keep`.
- `approve_keeping_by` — `approve_keeping`, recording who decided when it was not a person (`proposal::Proposal::decided_by`), for instance `approve everything`.
- `pub fn reject(root: &Path, id: &str) -> Result<proposal::Proposal>` — reject the pending proposal `id`. A sync's input is recorded, so the same change is not proposed again. An agent's text is dropped, and an agent may offer another.
- `pub fn reject_by(root: &Path, id: &str, by: Option<&str>) -> Result<proposal::Proposal>` — `reject`, recording who decided when it was not a person.
- `pub struct Decided` — the outcome for one proposal of a batch.
- `pub fn decide_all(root: &Path, decision: Decision, ids: &[String]) -> Vec<Decided>` — apply `decision` to each of the proposals `ids`, in order. A proposal that is missing, superseded or already decided is reported and the rest still run. The caller holds the repository's write lock for the whole batch, and indexes the notes once afterwards when an approval went through.
- `decide_all_by` — `decide_all`, recording who decided when it was not a person.
- `pub fn approve_waiting(root: &Path, by: &str) -> Vec<Decided>` — approve every proposal of the repository at `root` that waits, retire proposals included with all their notes (none is left out), and record `by` as who decided. The proposals are taken in the order of `proposal::pending_ids`; one that cannot be approved is reported and the rest still run. When the queue cannot be read, the one result is a failure with an empty id. The caller holds the repository's write lock for the whole batch, and indexes the notes once afterwards when an approval went through.
- `pub fn hold(root: &Path, id: &str, held: proposal::Held) -> Result<proposal::Proposal>` — record that a reviewer looked at the pending proposal `id` of the repository at `root` and left it for a person (`proposal::hold`).

And 31 more items.

Submodules: [[Submit Module]].

## Depends on

- [[Proposal Module]] — uses `Held`, `Proposal`, `approve_by`, `get`
- [[Sources Module]] — uses `CHANGED`, `GONE`, `changed_sources`, `file_hash`
- [[cw-illustrate]] — uses `file_for`, `library`, `limits`, `parse_pictures`
- [[Error]] — uses `Error`, `invalid`, `io`, `not_found`
- [[VaultMeta]] — uses `VaultMeta`, `load`, `load_for_change`, `save`
- [[NoteKind]] — uses `NoteKind`, `agent_sections`, `explainable`, `fact_fences`
- [[Manifest Module]] — uses `Explained`, `body_hash`
- [[Note Module]] — uses `TESTS_SECTION`, `split`

## Used by

- [[cw-wiki]] — from `a_batch_decision_by_a_reviewer_records_who_decided`, `a_brief_gives_the_section_about_tests_only_for_a_tested_note`, `a_brief_says_which_sections_are_the_agents`, `a_file_with_crlf_line_endings_holds_up_no_note`
- [[Submit Module]] — from `Review`, `check_base`, `explained`, `file_proposal`
- [[Briefing Module]] — from `brief_for`, `explain_sentence`, `launch_order`, `stop_launch`
- [[Review Module (api)]] — from `approve_proposal`, `decide_proposals`, `reject_proposal`, `review_proposal`
- [[Notes Module (api)]] — from `list_explanations`, `read_explanation`, `write_explanation`
- [[codelore]] — from `batch_and_claim_texts_follow_the_backend`, `skill_describes_the_sections_and_the_numbers`
- [[Proposals Module]] — from `approve`, `reject`
- [[Update Module (commands)]] — from `approve_everything`

## Tested by

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`
- and 3 more

```sh
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests under `crates/cw-wiki/tests/explanations/` run the whole queue-and-submit cycle against a temporary repository with a real vault. They hold these promises:

- The queue lists what waits, in the order behind, never explained, incomplete, and counts the whole vault whatever the filter, limit or claims.
- A brief gives the tests section only for a note a test reaches, and a submit with that section for any other note is refused.
- A submission is woven into the note and recorded, and the facts stay as the rules wrote them. A section sent alone completes an incomplete note and keeps what the other sections were written from. A faulty submission writes nothing and names each fault. A submission against an older note or older facts is turned back.
- A submission whose record cannot be saved (the test makes the registry file a folder) fails and leaves the note, its pictures and its record as they were; the same submission then goes through.
- A command block is accepted in `Run it locally` of a workflow note and refused in `How it works` of the guide from push to release.
- A note its owner edited gets a proposal and is not written.
- Pictures follow the sections that are sent.
- CRLF line endings and raw byte hashes do not make a note look behind.
- A batch decision by a reviewer records who decided.

Other suites touch the module from outside. A health test checks that drift looks only at the agent's sections. The plugin tests check that the skills name the limits and answers `submit` gives.

Unprotected: `approve`, `reject` and `hold` are reached mostly through the server and the app. The undo is tested for the registry save only; a failed write of the note or the pictures file has no test.

## Gotchas

- Every refusal of a submission is an `Outcome`, not an error. A real failure (the metadata cannot be saved, or this version cannot write a newer wiki) is an error, and the note is put back.
- A submit that sends only some sections of a note that is behind can still leave it behind: the kept sections stand on their old file hashes, and the `Saved` answer then says how many notes are still behind. Name every changed file you read in `read`, or send every section that is yours.
- One submit names at most `MAX_READ` files in `read`. When more files changed, send every section again.
- A section sent again without a picture loses its old picture. Pictures of sections not sent stay.
- Files the agent names as read are hashed and added as sources. A file named as read that is gone is not added.
- A tests section for a note no test reaches is refused. A note that lacks it when a test does reach it waits as incomplete.
- An approved agent proposal leaves the note in its owner's hands: the next change of its facts becomes a proposal again, never an overwrite.
- A rejected sync proposal records its input hash, so the same change is not proposed again. A rejected agent proposal records nothing.
- Only `approve_keeping` may take a `keep` list, and only for a retire proposal.
- The caller must refresh the search index after `Saved`; this module does not.

## See also

- [[_index]]
- [[cw-wiki]]
