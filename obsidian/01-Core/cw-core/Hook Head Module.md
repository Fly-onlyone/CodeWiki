---
tags: [core, cw-core, module]
---

# Hook Head Module

> The commit an agent hook last judged, for each repository.

## What it does

With auto explaining on, `codewiki hook stop` orders a sync when the wiki is behind the code, and `codewiki hook session-start` does at the start of a session. The stop hook runs at the end of every turn, so it must ask once for each commit and not again: an agent that declined, a sync that failed or a backend that is down would otherwise be ordered at every turn. One small text file for each repository, in `hook-head` under the data directory, holds the commit that was judged last: ordered for, or found not to be behind.

It is the one thing a hook writes, and it is never in the repository.

## Source

- `crates/cw-core/src/hook_head.rs` — module `cw_core::hook_head`

## How it works

1. `stop_hook` in [[codewiki]] calls `load`. `load` calls `file`. `file` calls `repo_id` in [[Paths Module]].
2. `session_start_hook` and `stop_hook` in [[codewiki]] call `save`. `save` calls `file`, then `Error::io` in [[Error]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub const DIR: &str` — name of the folder inside the data directory.
- `pub fn file(data_dir: &Path, root: &Path) -> PathBuf` — path of the file for the repository at `root`.
- `pub fn load(data_dir: &Path, root: &Path) -> Option<String>` — the commit judged last for the repository at `root`; `None` when none was, or the file cannot be read.
- `pub fn save(data_dir: &Path, root: &Path, commit: &str) -> Result<()>` — keep `commit` as the one judged last for the repository at `root`. Creates the folder when it is missing, and writes through a draft, so a reader never sees half a file.

## Depends on

- [[Error Module]] — uses `Result`
- [[Paths Module]] — uses `repo_id`
- [[Error]] — uses `io`

## Used by

- [[codewiki]] — from `session_start_hook`, `stop_hook`

## See also

- [[_index]]
- [[cw-core]]
