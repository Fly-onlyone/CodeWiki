---
tags: [core, codelore-mcp, module]
---

# Guard Module

> Which tool calls coding agents may make: folders closed to them in CodeLore's settings get no tools, and cross-project tools do not show listed projects.

## What it does

The user can close folders to coding agents in CodeLore's settings, and can stop agents from adding new projects. This module is the rule set that makes the MCP bridge obey. It decides whether a tool call may run, works out which repository a `repo` argument means, finds the listed project a folder belongs to, and removes closed repositories from lists that show many projects.

The functions are plain: they take paths and JSON values and return answers. They need no backend, so tests run without one.

## Source

- `crates/codelore-mcp/src/guard.rs` — module `codelore_mcp::guard`

## How it works

Session check: `session_folders` lists the folders the agent works in, which are the working directory and `CLAUDE_PROJECT_DIR` when set. `verdict` compares them with the closed list. If the list file cannot be read, the call is refused and the refusal names the file. If a closed entry covers a session folder, or lies inside one, the call is refused and names that entry. Otherwise it is `Open`. The one exception to a refusal, `open_project` for another folder, is made by [[Bridge]], not here.

Argument check: `repo_arg` sorts a `repo` argument into a path or an id-or-name. `lookup_name` gives the name to look up in the repository list. `target` returns the repository id when a registered repository answers, and otherwise an absolute folder path. `direct_path` and `path_of` turn it into a folder so it can be tested against the closed list.

Listed projects: when the owner switched off "Agents may open new projects", the bridge may not register a folder. `listed_project` then finds the project a call reaches without writing anything: the entry whose folder is the path, an entry of the same name for a folder of a remote backend, or the nearest listed folder above when both lie in the same git checkout. `worktree_parent` names the listed project a linked git worktree belongs to, so the refusal can say why a worktree is still refused. `find_repo`, `named` and `find_by_path` are the lookups beneath them.

List filtering: `hide_repos` removes closed entries from the repository list and returns their names. `hide_in_workspace` and `hide_in_contracts` remove those names from the cross-project views. A shared dependency left with fewer than two repositories is dropped. A matched call left with no visible provider moves to `unprovided`.

## Items

- [[Verdict]] — whether a tool call may go ahead.
- `pub fn session_folders(cwd: &Path, project_dir: Option<&Path>) -> Vec<PathBuf>` — the folders the session works in: the working directory, plus `CLAUDE_PROJECT_DIR` when set, made absolute against the working directory so that a relative value cannot slip past the list.
- [[RepoArg]] — A tool's `repo` argument: a folder path or a repository id or name.
- `pub fn repo_arg(value: &str, cwd: &Path) -> RepoArg` — A path when it is absolute, starts with a drive (`D:secret`, which Windows reads against that drive's current folder), starts with `.`, or contains a separator; otherwise an id or name. A path is made absolute against `cwd`, so a value with a drive is never taken for an id or name.
- `pub fn lookup_name(arg: &RepoArg, exists: impl Fn(&Path) -> bool) -> Option<String>` — the id or name to look up in `/v1/repos` for a `repo` argument, if any: an id or name as given, or the last component of a path that is not an existing folder. The backend falls back to that name when it cannot add the path (`cl-client`'s `repo_id`), so a missing path can still reach a listed repository. An existing folder needs no lookup.
- `pub fn named<'a>(listing: &'a Value, name: &str) -> Vec<&'a Value>` — every `/v1/repos` entry that `name` names case-insensitively, when it is no id: one entry may be the project meant, more are ambiguous.
- `pub fn find_repo<'a>(listing: &'a Value, id_or_name: &str) -> Option<&'a Value>` — the `/v1/repos` entry whose id equals `id_or_name` or whose name equals it case-insensitively (the rule of `cl-client`'s `repo_id`).
- `pub fn find_by_path<'a>(listing: &'a Value, path: &Path) -> Option<&'a Value>` — the `/v1/repos` entry whose folder is `path`. Folders are compared as they are on disk when they exist, and Windows ignores case, as the list of kept folders does; `path` must be absolute. Nothing is registered.
- `fn existing(path: &Path) -> Option<&Path>` — the nearest folder at or above `path` that exists.
- `pub fn listed_project<'a>(listing: &'a Value, path: &Path) -> Option<&'a Value>` — the listed project a call for `path` reaches while agents may not add projects, in this order: the entry whose folder `path` is; for a folder that is not on this machine (a remote backend's), the entry of that name, as the registering call falls back to; the nearest listed folder above `path` when `path` is in the same checkout (the same git top level, or neither is a git repository). Nothing is registered and nothing is written.
- `pub fn worktree_parent<'a>(listing: &'a Value, path: &Path) -> Option<&'a Value>` — the listed project that the linked git worktree at `path` belongs to.
- `pub fn resolve_id(listing: &Value, id_or_name: &str) -> Option<PathBuf>` — the `path` of the entry `id_or_name` names.
- `pub fn path_of(listing: &Value, id: &str) -> Option<PathBuf>` — the `path` of the entry whose id is `id`; a name does not count.
- `pub fn direct_path(arg: &RepoArg, cwd: &Path) -> PathBuf` — the folder a `repo` argument means when no registered repository answers to it: a path as it is, a bare word as a path under `cwd`. The backend would read a bare word against its own folder, so it is never sent one.
- `pub enum Target` — what the backend is given for a `repo` argument.
- `pub fn target(arg: &RepoArg, listing: Option<&Value>, cwd: &Path) -> Target` — an id or name that a registered repository answers to is that repository's id; any other word is a folder under `cwd`; a path stays a path.
- `verdict` — refused when the list cannot be read, or when an entry covers a session folder or lies inside one; the refusal names that entry.
- `pub fn hide_repos(listing: &mut Value, entries: &[PathBuf]) -> HashSet<String>` — remove the entries of a `/v1/repos` array whose folder is covered or holds an entry; returns their names.
- `pub fn hide_in_workspace(workspace: &mut Value, hidden: &HashSet<String>)` — drop hidden repositories from a `/v1/workspace` view and from its shared dependencies (a dependency left with fewer than two repositories goes).
- `pub fn hide_in_contracts(contracts: &mut Value, hidden: &HashSet<String>)` — drop hidden repositories from a `/v1/workspace/contracts` view: rows of every list keyed by a hidden `repo`, and hidden providers of a matched call. A visible call left with no visible provider moves to `unprovided`, so the lists keep adding up to each repository's counts. Known limitation: a visible route called only by a hidden repository leaves `matched` and does not appear in `unconsumed`, because a provider reference has no file or line to rebuild the row from. Fixing it needs the server to compute over visible repositories only.

And 5 more items.

## Depends on

- [[Agents Off Module]] — uses `blocking`, `covering`, `normalize`, `refusal`
- [[Error Module]] — uses `Result`
- [[Hook Briefed Module]] — uses `folder_key`
- [[RepoArg]] — uses `RepoArg`
- [[Verdict]] — uses `Verdict`

## Used by

- [[codelore-mcp]] — from `get_contracts`, `get_workspace`, `open_project`
- [[Bridge Module]] — from `session`, `visible_repos`
- [[Bridge]] — from `call`, `screen`
- [[Projects Module]] — from `close_listed`

## Tested by

17 tests inline in `crates/codelore-mcp/src/guard.rs`.

- `crates/codelore-mcp/src/tests/backend.rs`
- `crates/codelore-mcp/src/tests/kept.rs`
- `crates/codelore-mcp/src/tests/projects.rs`
- `crates/codelore-mcp/src/tests/review.rs`
- `crates/codelore-mcp/src/tests/screen.rs`
- `crates/codelore-mcp/src/tests/texts.rs`

```sh
cargo test -p codelore-mcp guard::
cargo test -p codelore-mcp tests::backend::
cargo test -p codelore-mcp tests::kept::
cargo test -p codelore-mcp tests::projects::
cargo test -p codelore-mcp tests::review::
cargo test -p codelore-mcp tests::screen::
cargo test -p codelore-mcp tests::texts::
```

## What the tests protect

The tests inside `crates/codelore-mcp/src/guard.rs` call the plain functions with paths and JSON values, so they need no backend. They hold these promises:

- A session folder covered by a closed entry, or one that holds it, is refused, and the refusal names the entry. A relative `CLAUDE_PROJECT_DIR` is made absolute first. A list that cannot be read refuses the call and names the file.
- A `repo` value is read as a path or a name. The backend never gets a bare word, and a missing path is looked up by its last component.
- Closed repositories leave the repository list, the workspace view and the contract lists.

Two files run the bridge against a stand-in backend and hold what an agent sees. `crates/codelore-mcp/src/tests/screen.rs` holds that a kept repository is refused by path, id or name, also when it is reached through the name fallback or was looked up too late, and that no tool runs for it. `crates/codelore-mcp/src/tests/projects.rs` holds the rules for adding projects. With that switched off nothing is registered; a listed project answers by path, id or name; a folder answers for a listed one only in the same checkout; a linked worktree is told what it is. A name that two projects share removes nothing.

The index also lists `crates/codelore-mcp/src/tests/backend.rs` and `crates/codelore-mcp/src/tests/texts.rs`. They check the backend connection and the wording of answers, not the guard.

Unprotected: the limit of `hide_in_contracts`, a visible route called only by a hidden repository, is not pinned. No test covers `listed_project` when `git` is missing.

## Gotchas

- A value like `D:secret` has a drive but no root. Windows reads it against that drive's current folder. `repo_arg` treats it as a path and makes it absolute, so it cannot pass as a name.
- The backend never gets a bare word. A word that no repository answers to becomes a folder under the working directory, because the backend would read it against its own folder.
- A missing path is looked up by its last component. This matches the backend's own fallback, so the check and the backend agree on the repository.
- A list that cannot be read closes everything. This is on purpose: it fails safe.
- `listed_project` registers nothing and writes nothing. A folder in the same checkout as a listed project counts as that project; a folder in another checkout does not.
- Known limit in `hide_in_contracts`: a visible route called only by a hidden repository leaves `matched` and does not show in `unconsumed`. A true fix needs the server to compute over visible repositories only.
- Names match without case, ids exactly. `path_of` accepts ids only.

## See also

- [[_index]]
- [[codelore-mcp]]
