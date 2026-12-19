---
tags: [core, cw-wiki]
---

# Git

> What git knows about a repository, each answer asked for once and only when a note needs it: most syncs remove nothing.

## What it does

A lazy view of what git knows about the repository, used when a sync decides about notes whose subject is gone. Each question (which files are recoverable, which changed, what is at HEAD, the full history, which files moved) runs a git command at most once and only when a note needs it. Most syncs remove nothing, so most syncs never run them.

## Source

- `crates/cw-wiki/src/gone.rs` — definition of `Git`

## How it works

Each answer sits in a `OnceCell`, filled by a function of the `git` module on the first call. `new` is cheap and builds nothing. `knew` says a commit once held a path, as a file or, from a folder set built from the history, as a folder. `nearest_held_folder` finds, for a path git never held, the nearest parent folder that a commit once held; `cited` in [[Gone Module]] then checks that this folder is gone from disk and from HEAD before it judges the path. `has_at_head` says the commit at HEAD still has the path, so the deletion is not committed. `holds` says git can bring a note back as it is now: the note file must be in the recoverable set, and so must its picture, if it has one. `of_generated`, `of_adopted` and `cited` in [[Gone Module]] use these answers.

## Items

Declared as `pub(crate) struct Git<'a>`.

Members:

- `pub(crate) fn new(root: &'a Path) -> Self` — internal method, returns `Self`; called by `generate_with`, `retire`.
- `pub(crate) fn root(&self) -> &Path` — the repository folder this view is of.
- `pub(crate) fn knew(&self, path: &str) -> bool` — true when a commit once held `path`, as a file or as a folder.
- `fn folders(&self) -> &HashSet<String>` — every folder a commit once held.
- `pub(crate) fn nearest_held_folder(&self, path: &str) -> Option<String>` — the nearest folder above `path` that a commit once held, for a path git never held itself.
- `pub(crate) fn has_at_head(&self, path: &str) -> bool` — true when the commit at `HEAD` still has `path`, as a file or as a folder: its deletion is not committed.
- `pub(crate) fn recoverable(&self) -> &HashSet<String>` — see `git::recoverable`.
- `pub(crate) fn changed(&self) -> Option<&HashSet<String>>` — see `git::changed`.
- `pub(crate) fn head(&self) -> Option<&HashSet<String>>` — see `git::at_head`.
- `pub(crate) fn history(&self) -> &HashSet<String>` — see `git::history_paths`.
- `pub(crate) fn moves(&self) -> &HashMap<String, String>` — see `git::moves`.
- `pub(crate) fn holds(&self, entry: &NoteEntry) -> bool` — true when git holds the note of `entry`, and its pictures, as they are on disk now.

## Depends on

- [[Git Module]] — uses `at_head`, `changed`, `history_paths`, `moves`
- [[cw-illustrate]] — uses `file_for`
- [[Gone Module]] — uses `nearest_folder`
- [[NoteEntry]] — uses `NoteEntry`

## Used by

- [[Gone Module]] — from `after_removal`, `cited`, `of_adopted`, `of_generated`
- [[Sync Module]] — from `Run`, `judge_hand_notes`
- [[Generate Module]] — from `generate_with`
- [[Moves Module]] — from `carry_moves`

## Tested by

3 tests inline in `crates/cw-wiki/src/gone.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- and 9 more

```sh
cargo test -p cw-wiki --lib gone::
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
```

## What the tests protect

No test builds this view alone. It is reached through the sync decisions of [[Gone Module]], so the tests protect what those decisions promise when git is asked.

Inline tests in `crates/cw-wiki/src/gone.rs` hold the folder search (`nearest_held_folder` gives the first parent folder in the history set, and none for a path in the root or under an unknown folder), the shape a code span needs to count as a path, and that a move changes only the moved path and only inside a code span.

The retire tests in the pipeline suite make real git repositories and pin the results that depend on these answers:

- a hand-written note about deleted code waits in one retire proposal once the deletion is committed, and stays while it is not;
- a note about a placeholder under a folder that is gone waits, and not when the folder's deletion is uncommitted or the folder still exists;
- a note whose links all lead nowhere waits too;
- a note changed after the proposal is not deleted by approving it, because git does not hold it as it is;
- when a file moves, the note follows it.

The plugin, agent-docs, decisions, briefing and explanation suites run syncs and submits on repositories where no subject is gone, so they reach this view without asking it anything that matters: a break in it would not show there. In particular the submit tests, which write explained notes and pictures, do not check that git holds a note's picture.

Unprotected: the once-only caching of each answer (a test would not notice a git command run twice), the condition that a note's picture must also be held by git, and `changed` being `None` outside a repository.

## Gotchas

- `changed` and `head` are `Option`. They are `None` when git cannot answer, for example no repository. Then `has_at_head` is false.
- `holds` checks the note file and its picture file, whose path comes from `cw_illustrate::file_for`. A note with a picture that git does not hold counts as unsaved.

## See also

- [[_index]]
- [[Gone Module]]
