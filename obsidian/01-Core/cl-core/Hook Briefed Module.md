---
tags: [core, cl-core, module]
---

# Hook Briefed Module

> The projects an agent hook has already judged for a session.

## What it does

The `PreToolUse` hook, `codelore hook tool-use`, runs before every file and shell call of an agent. It speaks only once about a thing: once for another project that has a wiki, once with a full card for a file of the session's own project, once with one line, and once with a reminder of the search tools. This module is the hook's memory. Without it the hook would repeat the same message at every call.

Each session has one small JSON file in the `hook-briefed` folder of the data directory. It lists, for the main agent and for each subagent, what was already judged. A subagent has its own context, so it is briefed on its own.

## Source

- `crates/cl-core/src/hook_briefed.rs` — module `cl_core::hook_briefed`

## How it works

The hook finds the agent's key with `agent_key`: its `agent_id`, or `main` when it has none. `folder_key` turns a project root into a stable text, so two spellings of one folder match: slashes, no `\\?\` prefix, no trailing slash, lower case on Windows. `kept` reads what this agent of this session was given, once and without a lock. If the root or file is there, the hook stays silent.

Otherwise the hook speaks or not and then keeps the value through `update`, or `mark` for a root. Values for the session's own project carry a prefix, so that a root, a file and the reminder do not mix: `CARD` for a full card, `LINE` for one line, `NONE` for a file no note describes, and `SEARCH` for the reminder. `Kept::cards` counts the `CARD` values, which is how the hook caps the cards.

`update` makes the change under a lock, because hooks of parallel tool calls run at the same moment. It makes a file `<session>.lock` with `create_new`, reads the file, lets the caller's closure choose the values to add, and writes them in one write through a draft that it renames, so a reader never sees half a file. Nothing is written when nothing is new. After `LOCK_TRIES` failed tries, a hook keeps nothing and its caller says nothing. A lock older than `LOCK_STALE` is taken over.

When the session file is new, `prune` deletes drafts and locks older than a day and the oldest session files beyond `MAX_SESSIONS` (50), never the current one. `within` tells whether a path is a folder or lies below it, by whole names. A session id that is not a plain name is hashed by `file`, so it cannot name another folder.

## Items

- `pub const DIR: &str` — name of the folder inside the data directory.
- `pub const MAX_SESSIONS: usize` — how many sessions are kept; older files are deleted when a new one starts.
- `pub const MAIN: &str` — the key of the main agent, which has no `agent_id`.
- `pub fn agent_key(agent_id: Option<&str>) -> &str` — the agent name to keep roots under: its `agent_id`, or `MAIN`.
- `pub fn folder_key(path: &Path) -> String` — A folder as text that two spellings of one folder share: separators as `/`, no `\\?\` prefix, no trailing separator, and lower case on Windows, where case does not tell two folders apart. The path should be canonical.
- `pub fn within(path: &Path, folder: &Path) -> bool` — whether `path` is `folder` or lies below it, by whole names.
- `pub fn file(data_dir: &Path, session: &str) -> PathBuf` — path of the file for `session`. A session id that is not a plain name is hashed, so it can never name another folder.
- `pub const CARD: &str` — prefix of a file that was given a full card.
- `pub const LINE: &str` — prefix of a file that was given one line.
- `pub const SEARCH: &str` — the value kept once the agent was reminded of the search tools.
- `pub const NONE: &str` — prefix of a file of the session's project that no note describes: the hook said nothing about it, and says nothing at its next edits either. Never counted as a card.
- `pub const LOCK_TRIES: u32` — how many times a hook tries to take a session's lock, `LOCK_WAIT` apart: 80 ms of pauses, or about 125 ms where the system timer ticks every 15.6 ms, and far below `LOCK_STALE`.
- `pub const LOCK_WAIT: std::time::Duration` — the pause between two tries to take the lock.
- `pub const LOCK_STALE: std::time::Duration` — how old a lock must be to be taken for one left by a hook that was killed. A hook holds it for a few milliseconds, and the host kills one after 5 s.
- `pub fn value(prefix: &str, file: &Path) -> String` — the value kept for `file` with `prefix` (`CARD`, `LINE`, `NONE`).
- [[Kept]] — what one agent of a session was given, read once.
- `pub fn kept(data_dir: &Path, session: &str, agent: &str) -> Kept` — what `agent` of `session` was given, with one read and no lock. A missing or unreadable file says nothing was.
- `pub fn seen(data_dir: &Path, session: &str, agent: &str, root: &Path) -> bool` — whether `agent` of `session` was judged for `root` before. A missing or unreadable file says no.
- `pub fn mark(data_dir: &Path, session: &str, agent: &str, root: &Path) -> Result<bool>` — keep `root` as judged for `agent` of `session`, through `update`. `true` when this call kept it, `false` when it was kept already (by a hook of a parallel call).
- `update` — change what `agent` of `session` was given, under the session's lock: read the file, let `decide` choose from what the agent has now the values to add and the answer, and write them in one write when any is new. Nothing is written when nothing is new. Creates the folder when it is missing, writes through a draft so a reader never sees half a file, and deletes the oldest sessions when a new one takes the number past `MAX_SESSIONS`. An error, a lock that cannot be taken included, keeps nothing.

And 7 more items.

## Depends on

- [[Error]] — uses `external`, `invalid`, `io`
- [[Kept]] — uses `Kept`, `has`, `root_seen`
- [[Error Module]] — uses `Result`
- [[Hash Module]] — uses `sha256_hex`
- [[Key]] — uses `path`

## Used by

- [[Tool Use Module]] — from `edit_facts`, `listed_id`, `other_project_hook`, `own_project_hook`
- [[Kept]] — from `cards`, `file_seen`, `has`, `root_seen`
- [[Briefing Module]] — from `other_project`
- [[Guard Module]] — from `same_folder`

## Tested by

14 tests inline in `crates/cl-core/src/hook_briefed.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`
- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cl-core --lib hook_briefed::
cargo test -p cl-wiki --test briefing
cargo test -p codelore --test plugins
```

## What the tests protect

The tests inside `crates/cl-core/src/hook_briefed.rs` hold these promises:

- Two spellings of one folder give one key, and `within` compares whole names, so `app2` is not inside `app`.
- A session name cannot lead out of the `hook-briefed` folder.
- Each agent of a session is judged on its own, so a subagent is briefed even when the main agent was.
- A file, a line and the search reminder are kept apart from project roots, and a file written before the prefixes existed still reads.
- A root is marked once, and the second mark says so. Nothing new writes nothing.
- Parallel changes lose no value. A lock that stays held keeps nothing, is left alone, and the hook gives up within a second, far before the 5 s stale age. The bound is loose on purpose: the pauses add up to 80 ms, but Windows sleeps in timer steps and a loaded runner slows file calls. A lock older than the stale age is taken over.
- Only the newest sessions are kept, a draft left for a day is deleted, and a folder that cannot be made gives an error.
- A broken file reads as nothing judged, not as an error.

The plugin tests in `crates/codelore/tests/plugins.rs` do not call this module. They check that both plugins register the before-tool hook with the commands `codelore hook tool-use` and its Codex form, with a matcher of exact tool names and a timeout of at most 5 seconds, because this hook runs at every file and shell call. The file `crates/cl-wiki/tests/briefing.rs` tests the briefing text of the session start and the end of a turn; it adds no check of this memory either.

Left unprotected: that `prune` never deletes the current session, and two hooks that both find a stale lock at the same instant.

## Gotchas

- A root is marked even when the hook said nothing, for example for a linked worktree. Judging it again would cost a git call at every tool call.
- A hook that cannot take the lock within its tries keeps nothing, so the card or briefing may come again at the next call. It is never an error for the agent.
- Two hooks that both find a stale lock at the same instant may both take it. The worst result is one lost value and one repeated message.
- A missing, unreadable or broken file reads as nothing judged, so the agent may be briefed again. `mark` and `update` fail when the folder cannot be made, but `seen` just says no.
- A hook killed between write and rename leaves a `*.tmp` draft, and one killed with the lock leaves a `*.lock`. Both are deleted after a day, and only when a new session starts.
- Older versions read the prefixed values as roots that match no folder, so the format stays readable both ways.
- The `folder_key` path should already be canonical. Case folding happens on Windows only.

## See also

- [[_index]]
- [[cl-core]]
