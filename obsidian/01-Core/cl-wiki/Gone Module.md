---
tags: [core, cl-wiki, module]
---

# Gone Module

> Notes whose subject is gone from the repository: which of them leave the vault in a sync, which stay, and why.

## What it does

Decides what a sync does with a note whose subject is gone from the repository. A note only the rules wrote leaves with its subject. A note that holds written work (an agent's explanation, or its owner's edits) leaves only when nothing is lost: the deletion is committed, and git holds the note as it is. Otherwise it stays, marked with a [[Gone]] reason. The module also cleans up after notes leave, and runs the approve and reject steps of a retire proposal.

## Source

- `crates/cl-wiki/src/gone.rs` — module `cl_wiki::gone`

## How it works

For a note CodeLore wrote, `of_generated` gives `Remove` or `Keep`. It keeps a note its owner kept as history (`History`), keeps with `Uncommitted` when a source file is still changed in the working tree, and with `Unsaved` when git does not hold the note. A note an agent explained is then kept as `Pending`: a sync never deletes it, and it waits in the retire proposal. Any other note is removed.

For a note its owner wrote, `cited` reads every code span that has the shape of a path (`path_in`) and sorts the paths into alive, moved, dead, and inferred (never in git, but under a folder git held that is gone). `of_adopted` then gives a `Hand`: `Unjudged`, `Alive`, `PartlyGone`, `Gone` with a reason, or `Dangling`.

`dangling` covers a note that names no path. It collects the notes the text links to when none of them exists, skipping embeds, files and attachments, the home note, maps (`_index`), the note itself, and notes about to be written. One link that resolves means no verdict. The reason is `History` if the owner already chose to keep the note, `Uncommitted` if a dead path is still at HEAD (`Gone` only), `Pending` if git holds the note, else `Unsaved`. `repath` rewrites moved paths inside code spans.

After notes leave, `after_removal` turns links to them into plain words in notes that stay. In an agent's note that marks it behind. A hand-edited note changes only when git holds it. Attachments only removed notes showed are deleted when git holds them, and `remove_empty_folders` sweeps empty folders.

`retire` approves a retire proposal and `keep_all` rejects it. When `retire` can delete no note because each changed or git does not hold it, it returns an error naming them, and the proposal waits. See [[Git]] for git facts.

## Items

- [[Git]] — what git knows about a repository, each answer asked for once and only when a note needs it: most syncs remove nothing.
- `fn nearest_folder(folders: &HashSet<String>, path: &str) -> Option<String>` — the nearest parent of `path` that is in `folders`.
- `pub(crate) enum Verdict` — what a sync does with a note whose subject is gone.
- `pub(crate) fn of_generated(entry: &NoteEntry, git: &Git) -> Verdict` — the verdict for a note CodeLore wrote that holds written work and has no place in the plan any more. A note an agent explained is never deleted by a sync, whatever the reason the plan dropped it: once nothing is lost by its deletion it waits in the retire proposal (`Gone::Pending`), and its owner decides. One its owner kept as history stays.
- `fn path_in(span: &str) -> Option<String>` — the repository path a code span of a note names, if it has the shape of one: `src/a.rs`, src/a.rs:12, `./src/`, `src\a.rs`. Whether such a path ever existed is the caller's question.
- `fn spans(text: &str) -> impl Iterator<Item = (bool, &str)>` — the code spans of a note, each with whether it stands inside backticks.
- `pub(crate) struct Cited` — the repository paths a note names in its text, by what became of them. A span that never named a path of the repository is in none of them.
- `pub(crate) fn cited(text: &str, git: &Git) -> Cited` — read the paths the note `text` names anywhere in it.
- `pub(crate) fn repath(text: &str, moved: &[(String, String)]) -> String` — the note `text` with each moved path it names replaced by where the file is now. Only code spans change, and only the path in them.
- `pub(crate) enum Hand` — what a sync finds about a note its owner wrote.
- `pub(crate) fn of_adopted(entry: &NoteEntry, cited: &Cited, links: &[String], git: &Git) -> Hand` — the verdict for a note its owner wrote, from the paths it names. `links` are the notes it links to when it names no path at all and none of them exists (`dangling`); they are looked at only then.
- `dangling` — the notes the text at vault path `from` links to when none of them exists, in order and each once; empty when there is no link to judge or at least one leads somewhere. Left out: embeds, links to files and attachments, to the home note, to a map (`_index`) and to the note itself. `registry` is the vault as it is before this sync's removals, and `planned` holds the lowercase names of the notes this sync is about to write.
- `pub(crate) const UNLINKED: &str` — how a line of `NoteEntry::behind` starts that says a link of the agent's became plain words because its note was removed.
- `pub(crate) struct Left` — A note that left the vault, with its text as it was.
- `pub(crate) struct Cleanup` — what `after_removal` changed beside the notes that left.
- `const ATTACHMENTS: &str` — folder of a vault for the files notes show. CodeLore writes no note there and judges none.
- `after_removal` — tidy the vault after the notes `left` were deleted from it and from `meta`, which the caller saves. A link to one of them becomes plain words in every note that stays. In a note an agent explained and nobody edited, that is the agent's text changing, so the note is marked behind. A note its owner wrote or edited is changed only when git holds it as it is. Only links to the notes that just left are touched: any other link that leads nowhere is its owner's to mend. An attachment that only removed notes showed is deleted, when git holds it.
- `pub(crate) fn remove_empty_folders(vault: &Path) -> Result<()>` — remove every folder of the vault that holds nothing, deepest first: a folder whose notes all left is no part of the wiki. Folders that are not for notes are left alone, empty or not.
- `pub(crate) fn retire(root: &Path, id: &str, keep: &[String], by: Option<&str>) -> Result<Proposal>` — approve the retire proposal `id` of the repository at `root`: delete the notes it names, except those in `keep` (vault paths), which stay as history. A note is deleted only if it is still the note the proposal saw, still marked as waiting for this decision, and held by git as it is. One that fails any of these stays, is named in `Proposal::stayed`, and is judged again by the next sync. When that is every note, nothing was decided: the proposal waits on, and the error says why. `by` names who decided when it was not a person.
- `pub(crate) fn keep_all(root: &Path, id: &str, by: Option<&str>) -> Result<Proposal>` — reject the retire proposal `id`: every note it names stays, as history, and is not proposed again. `by` names who decided when it was not a person.

And 4 more items.

## Depends on

- [[Git]] — uses `Git`, `changed`, `has_at_head`, `holds`
- [[Proposal Module]] — uses `Inferred`, `Proposal`, `close_retire`, `get`
- [[VaultMeta]] — uses `VaultMeta`, `load_for_change`, `registry`, `save`
- [[Explanation Module]] — uses `extract`, `unlink_dead`, `weave`
- [[Error]] — uses `invalid`, `io`
- [[cl-core]] — uses `VAULT_DIR`
- [[cl-illustrate]] — uses `file_for`
- [[Error Module]] — uses `Result`

## Used by

- [[Sync Module]] — from `choose_leaving`, `finish`, `judge_hand_notes`, `remove_leaving`
- [[cl-wiki]] — from `apply_action`, `update_behind`
- [[Explanations Module]] — from `approve_keeping_by`, `reject_by`
- [[Git]] — from `nearest_held_folder`

## Tested by

3 tests inline in `crates/cl-wiki/src/gone.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- and 9 more

```sh
cargo test -p cl-wiki --lib gone::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test health
```

## What the tests protect

The inline tests hold the small rules: the nearest held folder is the first parent in the set, a code span names a path only when it has the shape of one, and a move changes only the moved path inside a code span.

The pipeline tests run real syncs, mostly on git repositories, and pin the promise that written work is never lost:

- a note nobody wrote in goes with its subject at once;
- written work waits until the deletion is committed, and stays when git cannot bring it back;
- a note an agent explained is never deleted by a sync: it waits in a retire proposal, and approving deletes it and its pictures;
- hand-written notes about deleted code wait in one retire proposal; one that also names a living file stays; one whose links all lead nowhere waits;
- a placeholder path waits only when its folder is gone and the deletion committed;
- approving can leave notes out, which stay as history; rejecting keeps all; a note edited after the proposal is not deleted; a file that comes back takes its note out;
- an approval that can delete nothing says so and the proposal waits;
- links to retired notes become plain words, attachments only they showed go, and empty folders go;
- a note follows a file that moved, a move with several possible ends carries nothing, and the note of a removed crate or program does not go to a new one;
- a note whose code is gone waits for no agent.

The briefing tests check that a note waiting to be retired is not counted as a note of the wiki. The other suites reach this code only in passing.

Unprotected: `dangling` skipping embeds, file links and planned notes, and an unreadable note during removal.

## Gotchas

- `retire` deletes a note only if it is still `Pending`, its text hash equals what the proposal saw, and git holds it. A note failing any test stays and is judged again at the next sync. When every note fails and none was kept by choice, nothing is decided and the call is an error.
- Only links to notes that just left are changed. Other dead links are the owner's to mend.
- Folders starting with a dot, `_Templates` and `_Attachments` are never swept.
- A note that names no repository path is judged gone only when it has links and every one of them leads to a missing note. A note with no path and no such links is never judged.
- A path git never held counts only when its nearest held folder is gone from disk and from HEAD; a misspelled path in a live folder is not judged.
- A note's picture file goes with it. Its path is `cl_illustrate::file_for` of the note's path, and the note is kept as unsaved when git does not hold that file.

## See also

- [[_index]]
- [[cl-wiki]]
