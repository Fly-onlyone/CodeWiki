---
tags: [core, cl-wiki, module]
---

# Git Module

> Minimal git access through the `git` command line.

## What it does

Many places need small answers from git: what is HEAD, has the code moved since the wiki was written, which paths were renamed, which notes can git bring back, and is this folder a linked worktree. This module answers them by running the `git` command line. It does not link a git library. Every failure becomes `None`, an empty set or `false`, so callers never handle a git error.

## Source

- `crates/cl-wiki/src/git.rs` — module `cl_wiki::git`

## How it works

Two private helpers run `git -C <root>`. `raw` returns the output as printed, sets `core.quotepath=off` so paths with other letters than ASCII stay readable, and passes `--no-optional-locks` (the constant `READ_ONLY`). `run` returns trimmed output. Both give a result only when git exits with success.

`head_commit` runs `rev-parse --verify HEAD`. `changed_files` runs `diff --name-only base..HEAD`. `vault_is_behind` compares the commit the wiki was generated at with HEAD. If they are equal the wiki is current. If not, it lists the changed files and asks `Unlisted` ([[Scan Module]]) about each. The wiki counts as behind only when at least one file is not covered, that is, one a sync could read. The vault, an editor's folder, skipped folders and what `.codeloreignore` names (or the legacy `.codewikiignore`, which is still read) do not count. If the old commit is unknown (rebased away, shallow clone) the wiki counts as behind.

The rest serves notes whose subject is gone or moved:

- `history_paths` lists every path any commit of any branch ever held.
- `moves` reads renames from the log and follows each chain to the last path; a path renamed back and forth does not loop.
- `at_head` lists paths in the commit at HEAD. `changed` lists paths with uncommitted changes.
- `recoverable` lists vault notes that are tracked and unchanged since their last commit, so git can bring them back as they are.

`is_linked_worktree` compares the git directory and the common directory. `main_checkout` finds the folder of the common directory, and `repo_name` uses it, so a wiki synced in a worktree keeps the name of its main repository.

## Items

- `pub(crate) const READ_ONLY: &str` — what every git command that reads the working tree starts with. `git status` writes the index when it can refresh it, and takes the lock of the index for that: a commit the user or an agent makes at that moment fails, and a CodeLore that ends meanwhile leaves the lock behind, which stops every later commit. A program that only reads must not take it.
- `fn raw(root: &Path, args: &[&str]) -> Option<String>` — standard output of a git command as it was printed. `None` when git is missing, `root` is no repository or the command fails.
- `fn entries(out: &str) -> impl Iterator<Item = &str>` — the entries of an output asked for with `-z`.
- `pub fn history_paths(root: &Path) -> HashSet<String>` — every path under `root` that a commit of any branch ever held, deleted ones included. Empty outside a repository.
- `pub fn moves(root: &Path) -> HashMap<String, String>` — where each path that git saw renamed is now: the old path, and the last path of its chain of renames. Empty outside a repository.
- `pub fn at_head(root: &Path) -> Option<HashSet<String>>` — paths under `root` in the commit at `HEAD`. `None` outside a repository or before the first commit.
- `pub fn changed(root: &Path) -> Option<HashSet<String>>` — paths under `root` with a change that is not committed: edited, added or deleted, staged or not. `None` outside a repository.
- `pub fn recoverable(root: &Path) -> HashSet<String>` — Vault-relative paths of the notes git can bring back as they are now: tracked, and without a change since their last commit, staged or not. Empty outside a repository.
- `fn run(root: &Path, args: &[&str]) -> Option<String>` — private function, returns `Option<String>`; called by `changed`, `changed_files`, `head_commit`, `is_linked_worktree` and 2 more.
- `pub fn head_commit(root: &Path) -> Option<String>` — commit id of `HEAD`, or `None` outside a repository or before the first commit.
- `pub fn vault_is_behind(root: &Path, generated: Option<&str>) -> bool` — true when the code moved on since the vault was generated at commit `generated`. Commits that touch only what a sync never reads do not count (`cl_parse::Unlisted`): the vault itself, since committing the wiki must not make the wiki look out of date, an editor's folder, and what `.codeloreignore` names. An agent is ordered to sync a wiki that is behind, and such a sync would change nothing.
- `pub fn changed_files(root: &Path, base: &str) -> Option<Vec<String>>` — Repo-relative paths changed between `base` and `HEAD`. `None` when `base` is unknown to the repository (rebased away, shallow clone).
- `pub fn is_linked_worktree(root: &Path) -> bool` — true when `root` is a linked worktree: its git directory is not the repository's common one. Any failure counts as false. Git 2.31 and later print both directories as absolute paths when asked with `--path-format=absolute`. An older git echoes the flag it does not know as a line of its own and prints paths relative to `root`, so that line is skipped and a relative path is read against `root`.
- `pub fn repo_name(root: &Path) -> Option<String>` — the name of the repository at `root`, as its wiki calls it: the name of its folder. A linked worktree is a second copy of a repository in a folder named after a task, so it takes the name of its main checkout: a wiki synced in a worktree is the same wiki, and is merged back.
- `pub fn main_checkout(root: &Path) -> Option<std::path::PathBuf>` — the main checkout of the repository that the linked worktree `root` belongs to: the folder that holds the repository's common git directory. `None` when `root` is no linked worktree.

## Depends on

- [[cl-core]] — uses `VAULT_DIR`
- [[Scan Module]] — uses `read`

## Used by

- [[Git]] — from `changed`, `head`, `history`, `moves`
- [[Service Module]] — from `is_stale`, `reindex`, `run_update`
- [[Briefing Module]] — from `brief_for`, `stop`
- [[Tool Use Module]] — from `backend_skipped`, `other_project_hook`
- [[Repos Module]] — from `main_of`
- [[Submit Module]] — from `explained`
- [[Generate Module]] — from `generate_with`
- [[Gitintel Module]] — from `working_tree_changes`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/git.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline/retire.rs`

```sh
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test git
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The tests in their own file run these functions against real git repositories made in temporary folders. They pin these promises:

- `history_paths` keeps deleted paths, and `moves` follows a chain of renames to its last path while a plain deletion is no move;
- a deletion that is not committed is still in `at_head`;
- only a tracked note with no change since its last commit, staged or not, is `recoverable`;
- a repository inside a bigger checkout reads its own paths, not the paths of the outer one;
- with no git repository nothing is known and nothing is recoverable, and no error shows;
- reading the changes never writes the git index, so it never takes its lock;
- only a change that a sync would read puts the wiki behind: a commit that touches only the vault, an editor's folder or a path `.codeloreignore` names does not, while code, a deleted source file, a change to the ignore file, an unknown base commit and a wiki never synced do.

The pipeline tests of retiring notes reach the module through the sync: a deletion that is not committed keeps a note, a commit lets it wait in a retire proposal, a file that moved is followed, an approval deletes nothing while git is out of reach, and a worktree gets the name of its main checkout (`repo_name` is checked there for both folders). The briefing tests reach it through the order to sync a wiki that is behind and the check that tells a linked worktree from its main checkout.

Unprotected: a missing `git` program, git older than 2.31 with its relative paths and the echoed flag line, and a rename moved back and forth.

## Gotchas

- Commits that touch only files a sync never reads (the vault, an editor's folder, ignored paths) never make the wiki look behind. Committing the wiki must not make it stale, and an agent ordered to sync would find nothing to change.
- A command that reads the working tree must start with `--no-optional-locks`. `git status` otherwise takes the lock of the index to refresh it, so a commit made at that moment fails, and a program that ends meanwhile leaves the lock behind.
- `Unlisted` knows less than the real walk: it does not ask about `.gitignore`, an ignore file in a folder below the root, Go's `vendor` folder or a linked worktree inside the repository. A commit touching only such paths still counts as behind. That errs on the safe side.
- Both ignore files count: `.codeloreignore` wins where the two name a path, and the legacy `.codewikiignore` is read until a later release removes it.
- Without a HEAD (no repository, or no commit yet) the answers are `None`, and `vault_is_behind` compares the two optional values directly.
- `changed` and `recoverable` strip the path prefix of `root` inside a bigger checkout, because `status` names paths from the top of the checkout. Without that, a repository inside a bigger one would read wrong paths.
- Git before 2.31 does not know `--path-format=absolute`. It echoes the flag as an output line and prints relative paths. The code skips that line and reads relative paths against the root.
- A missing `git` program is silent: everything reads as no repository.

## See also

- [[_index]]
- [[cl-wiki]]
