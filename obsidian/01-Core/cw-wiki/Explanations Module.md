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

`submit` goes through gates in order:

- The note file must exist, `base` must equal the hash of the current text, and no source file may have changed since the last sync. Otherwise the answer is `SyncFirst` or `Changed`.
- Each section must be one the agent owns, sent once, non-empty, within the word limit, with no `#` or `##` heading.
- The woven note must pass the strict linter. A fault the note already had is ignored.
- Pictures must name an owned section, at most one per section, and pass `cw_illustrate::review`.

If all pass, the text is woven in and `record` stores who explained it and the hashes of the sources and of the files named in `read`. Sections not sent are kept, with the earlier hashes of the files they were written from, so a note whose kept sections stand on a changed file stays behind. `Saved` then carries `behind`, `kept` and a message that names the files and says how to clear it. A note edited by its owner is not written: `create_agent` files a proposal, and the outcome is `Proposed`.

## Items

- `pub const MAX_LIMIT: usize` — notes a queue lists at most. An agent writes a note at a time, and each costs its user's allowance.
- `pub const MAX_SECTION_WORDS: usize` — words an agent's text for one section holds at most.
- `pub const MAX_READ: usize` — files beside the note's sources that a submission may name as read.
- [[Counts]] — how many notes wait for an agent.
- `pub enum Why` — why a note waits.
- `pub struct Waiting` — one note of the queue.
- `pub struct Queue` — public struct; used by `every`, `list_explanations`, `queue`.
- `pub struct Scope` — which waiting notes a queue lists.
- `pub fn waiting_counts(root: &Path) -> Result<Counts>` — how many notes of the repository at `root` wait for an agent.
- `pub fn queue(root: &Path, scope: &Scope) -> Result<Queue>` — the notes that wait for an agent, as far as `scope` asks. Notes another agent holds are left out before the limit applies.
- `pub fn every(root: &Path, claimed: &[String]) -> Result<Queue>` — every waiting note, with no limit and no filter, in queue order. Notes in `claimed` are marked.
- `pub fn brief(root: &Path, path_or_name: &str) -> Result<Brief>` — what an agent needs to explain the note at vault path or name `path_or_name`.
- `pub struct Written` — the text an agent wrote for one section.
- `pub struct Submission` — what an agent sends for one note.
- `pub enum Outcome` — what became of a submission. Each is an answer, not an error: an agent acts on every one of them.
- `pub fn submit(root: &Path, path_or_name: &str, submission: &Submission) -> Result<Outcome>` — take what an agent wrote for the note at vault path or name `path_or_name`: check it, weave it into the note, save its pictures and record what it was written from. See `Outcome` for what can come of it. The search index is the caller's to refresh after `Saved`.
- `pub fn approve(root: &Path, id: &str) -> Result<proposal::Proposal>` — approve the pending proposal `id`: write the note, and for an agent's proposal its pictures and the record of who explained it. After a sync's proposal the note counts as reviewed for that input, so the same change is not proposed again. After an agent's proposal the note stays its owner's: it was edited by hand and nothing overwrites it, so the next change of its facts is a proposal again.
- `pub fn approve_keeping(root: &Path, id: &str, keep: &[String]) -> Result<proposal::Proposal>` — `approve`, for a retire proposal with some of its notes left out: `keep` holds the vault paths of the notes that stay, as history. The others are deleted where git holds them (`crate::gone`). Any other proposal is about one note and takes no `keep`.
- `pub fn reject(root: &Path, id: &str) -> Result<proposal::Proposal>` — reject the pending proposal `id`. A sync's input is recorded, so the same change is not proposed again. An agent's text is dropped, and an agent may offer another.
- `pub fn decide_all(root: &Path, decision: Decision, ids: &[String]) -> Vec<Decided>` — apply `decision` to each of the proposals `ids`, in order. A proposal that is missing, superseded or already decided is reported and the rest still run. The caller holds the repository's write lock for the whole batch, and indexes the notes once afterwards when an approval went through.

And 30 more items.

## Depends on

- [[Proposal Module]] — uses `Offer`, `Proposal`, `approve`, `create_agent`
- [[cw-illustrate]] — uses `MAX_PICTURES`, `file_for`, `library`, `limits`
- [[Generate Module]] — uses `CHANGED`, `GONE`, `changed_sources`, `file_hash`
- [[VaultMeta]] — uses `VaultMeta`, `load`, `load_for_change`, `registry`
- [[NoteKind]] — uses `NoteKind`, `agent_sections`, `explainable`, `fact_fences`
- [[Error]] — uses `Error`, `invalid`, `io`, `not_found`
- [[Explanation Module]] — uses `extract`, `weave`
- [[Manifest Module]] — uses `Explained`, `body_hash`

## Used by

- [[cw-wiki]] — from `a_brief_gives_the_section_about_tests_only_for_a_tested_note`, `a_brief_says_which_sections_are_the_agents`, `a_file_with_crlf_line_endings_holds_up_no_note`, `a_hand_edited_incomplete_note_does_not_wait`
- [[Api Module]] — from `approve_proposal`, `decide_proposals`, `list_explanations`, `read_explanation`
- [[Briefing Module]] — from `brief_for`, `explain_sentence`, `launch_order`, `stop_launch`
- [[codewiki]] — from `batch_and_claim_texts_follow_the_backend`, `write_notes_skill_follows_the_tools_and_the_limits`
- [[Generate Module]] — from `generate_with`
- [[Counts]] — from `Counts`
- [[Report]] — from `Report`

## Tested by

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests in `crates/cw-wiki/tests/explanations.rs` run the whole queue-and-submit cycle against a temporary repository with a real vault. They hold these promises:

- The queue lists what waits, in the order behind, never explained, incomplete, and counts the whole vault whatever the filter, limit or claims.
- A brief gives the tests section only for a note a test reaches, and a submit with that section for any other note is refused.
- A submission is woven into the note and recorded. A section sent alone completes an incomplete note and keeps what the other sections were written from. A faulty submission writes nothing and names each fault. A submission against an older note or older facts is turned back.
- A command block is accepted in `Run it locally` of a workflow note and refused in `How it works` of the guide from push to release.
- A note its owner edited gets a proposal and is not written.
- Pictures follow the sections that are sent.
- CRLF line endings and raw byte hashes do not make a note look behind.

The briefing, health, pipeline and plugin tests check that the counts and limits reach the briefing, the health report, a sync and the plugin texts.

Left unprotected: `approve`, `reject` and `decide_all` are reached mostly through the server and the app, so a mistake in what a rejected proposal records would need a test elsewhere to show.

## Gotchas

- Every refusal is an `Outcome`, not an error. The agent is expected to act on each one.
- A submit that sends only some sections of a note that is behind can still leave it behind: the kept sections stand on their old file hashes. `Saved` says so, with the files and what to do. Name every changed file you read in `read`, or send every section that is yours.
- One submit names at most `MAX_READ` files in `read`. When more files changed, send every section again.
- A section sent again without a picture loses its old picture, since that picture explained the old text. Pictures of sections not sent stay.
- Files the agent names as read are hashed and added as sources. Changing one later marks the note behind. A file named as read that is gone is not added.
- A tests section for a note no test reaches is refused. A note that lacks it when a test does reach it waits as incomplete.
- An approved agent proposal leaves the note in its owner's hands: `approve` restores the owner's body hash. The next change of its facts becomes a proposal again, never an overwrite.
- A rejected sync proposal records its input hash, so the same change is not proposed again. A rejected agent proposal records nothing.
- Only `approve_keeping` may take a `keep` list, and only for a retire proposal.
- The caller must refresh the search index after `Saved`; this module does not.

## See also

- [[_index]]
- [[cw-wiki]]
