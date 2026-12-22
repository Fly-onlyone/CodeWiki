---
tags: [core, cl-vault, module]
---

# Proposal Module

> The review queue: proposed changes to human-edited notes.

## What it does

The review queue for notes a person edited. CodeLore never overwrites such a note. When new text is ready, a proposal stores it beside the note, with a diff to read. Nothing in the vault changes until a person approves.

Three kinds of proposal exist. A sync proposes when the code under a note changed. A coding agent proposes when it explained a note whose owner had edited it. A retire proposal asks to delete notes the owner wrote about code that is gone. All are stored as files and shown in the app and on the command line.

## Source

- `crates/cl-vault/src/proposal.rs` — module `cl_vault::proposal`

## How it works

Each proposal lives in a `proposals` folder under the metadata folder, as files with one id: a `.json` record (the `Proposal` type), the proposed text as `.md`, a unified `.patch`, and for an agent with pictures an `.openui` file.

`create` queues a sync's proposal. `create_agent` queues an agent's, named by a hash of the proposed text and pictures, so the same offer twice is one proposal. Both go through `create_as`, which first deletes an older pending proposal of the same note and the same kind, then writes the files. The record stores `base_hash`, the hash of the note as it was. A sync's id is the note slug plus a hash; an agent's has `agent` in the middle.

`create_retire` takes `Retired` notes, sorted by path, and makes one proposal for all of them, with id `retire-` and a hash of their paths and base hashes. Its `.md` lists, per note, the gone paths git held (`cited`), the gone folders of paths git never held (`inferred`), and links that lead nowhere (`links`). The same notes found again return `None`. Different notes replace the proposal. An empty list removes a pending one. `close_retire` records the decision; deleting the notes is the caller's work, since only the caller knows what git holds.

`approve` re-reads the note. If its hash is not `base_hash` any more, the proposal becomes `Superseded` and an error asks for a new one. Otherwise it writes the proposed text and marks the proposal `Approved`. `reject` marks it `Rejected`. `supersede` marks a pending proposal overtaken.

`pending_ids` lists pending ids, reading only the id and status of each record. `pending_count` is its length. The backend status reports the ids, because a replacement leaves the number unchanged.

## Items

- `pub enum ProposalStatus` — public enum; used by `Head`, `Proposal`, `close_retire`.
- `pub enum ProposalKind` — what made a proposal.
- `pub struct Retired` — one note a retire proposal would delete.
- `pub struct Inferred` — A path a note names that git never held, with the nearest folder above it that git held and that is gone now.
- `pub struct Proposal` — public struct; used by `ProposalDetail`, `approve`, `approve_by`, `approve_keeping` and 21 more.
- `pub struct Held` — A reviewer's note on a pending proposal: it did not decide it, and says why a person should.
- `create` — queue a sync's proposal. `current` is the note text on disk, empty for a new note. An earlier pending proposal of a sync for the same note is replaced; one of an agent stays.
- `create_agent` — queue an agent's proposal: the note with the agent's sections woven in, and what comes with it. An earlier pending proposal of an agent for the same note is replaced; one of a sync stays, since it says something else: that the facts changed.
- `pub fn create_retire(vault: &Path, mut notes: Vec<Retired>) -> Result<Option<Proposal>>` — queue the proposal to delete `notes`, which their owner wrote about code that is gone: one proposal for all of them, which a person decides as a whole, leaving out the notes they want to keep. With no notes nothing is queued. A pending retire proposal for other notes is replaced; one for these same notes stays as it is, and `None` says so.
- `close_retire` — record the decision on the pending retire proposal `id`. What the decision does to the notes is the caller's work: it needs to know what git holds, which this crate does not. `by` names who decided when it was not a person (`Proposal::decided_by`).
- `pub fn list(vault: &Path) -> Result<Vec<Proposal>>` — all proposals, sorted by id.
- `pub fn pending_ids(vault: &Path) -> Result<Vec<String>>` — the ids of the proposals that wait for a decision, in the order of `list`. Reads only the `id` and the `status` of each proposal file, so a patch or a text is never loaded. The ids say more than their number: a proposal that replaces a pending one for the same note leaves the number as it was.
- `pub fn get(vault: &Path, id: &str) -> Result<Proposal>` — public function, returns `Result<Proposal>`; called by `approve_by`, `approve_keeping_by`, `close_retire`, `get_proposal` and 5 more.
- `pub fn proposed_text(vault: &Path, id: &str) -> Result<String>` — proposed full text of the note.
- `pub fn patch_text(vault: &Path, id: &str) -> Result<String>` — public function, returns `Result<String>`; called by `get_proposal`.
- `pub fn pictures_text(vault: &Path, id: &str) -> Result<String>` — the pictures file an agent's proposal would give the note; empty when it carries none.
- `pub fn approve_by(vault: &Path, id: &str, by: Option<&str>) -> Result<Proposal>` — `approve`, recording who decided when it was not a person (`Proposal::decided_by`).
- `pub fn supersede(vault: &Path, id: &str) -> Result<()>` — mark the pending proposal `id` as overtaken: what it would write is no longer true of the repository, so it can no longer be approved. A proposal that is not pending is left as it is.
- `pub fn reject_by(vault: &Path, id: &str, by: Option<&str>) -> Result<Proposal>` — `reject`, recording who decided when it was not a person (`Proposal::decided_by`).
- `pub fn hold(vault: &Path, id: &str, held: Held) -> Result<Proposal>` — record that a reviewer looked at the pending proposal `id` and left it for a person: `held` says who and why. A later hold replaces an earlier one. The proposal stays pending. Fails when it is not pending.

And 14 more items.

## Depends on

- [[Error]] — uses `external`, `invalid`, `io`, `not_found`
- [[Manifest Module]] — uses `Explained`, `body_hash`
- [[Error Module]] — uses `Result`
- [[Hash Module]] — uses `sha256_hex`
- [[Logs Module]] — uses `timestamp`
- [[Key]] — uses `path`
- [[VaultMeta]] — uses `dir`

## Used by

- [[cl-wiki]] — from `a_batch_decision_by_a_reviewer_records_who_decided`, `a_fault_the_owner_wrote_is_not_held_against_the_agent`, `a_note_about_a_placeholder_in_a_folder_that_is_gone_waits_to_be_retired`, `a_note_its_owner_edited_gets_a_proposal_and_is_not_written`
- [[Explanations Module]] — from `approve`, `approve_keeping`, `approve_keeping_by`, `approve_waiting`
- [[Review Module (api)]] — from `ProposalDetail`, `approve_proposal`, `get_proposal`, `list_proposals`
- [[Sync Module]] — from `Run`, `choose_leaving`, `judge_hand_notes`, `propose_retire`
- [[Gone Module]] — from `Cited`, `cited`, `keep_all`, `pending_retire`
- [[cl-server]] — from `repo_with_proposals`, `the_status_names_a_proposal_that_replaced_another`
- [[codelore]] — from `approve_everything_approves_what_an_update_queues`, `approving_a_retire_proposal_deletes_its_notes_except_those_kept`
- [[Submit Module]] — from `file_proposal`, `submit`

## Tested by

20 tests inline in `crates/cl-vault/src/proposal.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/proposals.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/retire.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`
- and 1 more

```sh
cargo test -p cl-vault --lib proposal::
cargo test -p cl-server --test api
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline tests work on a temporary vault:

- Creating a proposal never touches the note. Approving writes it. Approval refuses, and marks the proposal overtaken, when the note changed meanwhile. Rejecting leaves the note alone.
- Only pending proposals count. A newer proposal for the same note replaces the pending one; a replacement keeps the count but changes the ids.
- An agent's proposal carries what it explained and its pictures. Sync and agent proposals do not replace each other. An old proposal reads as a sync's.
- One retire proposal names every note and touches none. The same notes give one proposal, other notes replace it, a decided one stays decided.
- Who decided is recorded. A hold survives a save, only a pending proposal can be held, and an identical resubmission keeps the hold.
- Ids that leave the proposals folder are refused.

The wiki suites add the flows around it. A note edited by hand gets a sync proposal with the new facts, the agent's words and the owner's line. A hand-written note about deleted files, or links that all lead nowhere, waits in one retire proposal. So does an explained note whose code is gone once the deletion is committed, or a suite note the new plan no longer makes. Approving deletes such notes and their pictures, and rejecting keeps every note. A note edited after the proposal is not deleted, and a file that comes back takes its note out. A waiting proposal for a note whose subject is gone is overtaken. Approving everything decides all kinds in one call.

The command line tests of [[Tests of codelore]] check that `update` queues a proposal, `approve` applies it, `reject` leaves the note, and `--keep` keeps a retire note.

Unprotected: a damaged proposal file, and two people deciding at once.

## Gotchas

- A sync proposal and an agent proposal for the same note live side by side. A new one replaces only a pending proposal of its own kind.
- Only pending proposals can be approved or rejected. Any other state is an error.
- A retire proposal can be neither approved nor rejected with `approve` or `reject` in this module; use `close_retire`, which the caller wraps with the deletion.
- A decided retire proposal is never replaced or removed by a later sync.
- Compare `pending_ids`, not `pending_count`, to see whether the queue changed. A replacement keeps the count.
- `hold` marks a proposal as looked at by a reviewer who left it for a person. It stays pending and can still be approved.
- `check_id` allows only letters, digits, dash and underscore. Ids come from API callers, so one must never name a path outside the folder.
- A new note has an empty `base_hash`. Approval then expects that the file does not exist yet.
- `approve` writes the text but does not update the note's manifest entry. The caller, for example `approve` in [[Explanations Module]], does that.

## See also

- [[_index]]
- [[cl-vault]]
