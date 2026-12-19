---
tags: [core, cw-core, module]
---

# Hook Head Module

> The commit an agent hook last judged, for each repository.

## What it does

Remembers, for each repository, the last commit an agent hook judged. With auto explaining on, `codelore hook stop` orders a sync when the wiki is behind the code, and `codelore hook session-start` does the same at the start of a session. The stop hook runs at the end of every turn, so it must ask once for each commit and not again. Without this memory, an agent that declined, a sync that failed or a backend that is down would be ordered again at every turn.

One small text file for each repository, in the `hook-head` folder of the data directory, holds the commit: either ordered for, or found not to be behind. It is the one thing a hook writes, and it is never in the repository.

## Source

- `crates/cw-core/src/hook_head.rs` — module `cw_core::hook_head`

## How it works

`file` builds the path: the data directory, then `hook-head`, then `<repo id>.txt`. The repo id comes from `repo_id` in [[Paths Module]], so two repositories never share a file.

`load` reads the file and trims it. It returns `None` when the file is missing, unreadable or empty. The stop hook compares the result with the current commit and stays quiet when they match.

`save` creates the folder if needed, writes the commit and a newline into a `.tmp` draft next to the file, then renames the draft over the file. A reader sees the old text or the new text, never half of it. Any failure becomes an `Error::io` that names the path.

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

- [[Hook Module]] — from `session_start_hook`, `stop_hook`

## Tested by

3 tests inline in `crates/cw-core/src/hook_head.rs`.

```sh
cargo test -p cw-core --lib hook_head::
```

## What the tests protect

The tests inside `crates/cw-core/src/hook_head.rs` hold these promises:

- The commit judged last is kept for each repository on its own, so saving for one repository never changes what another loads. A later commit replaces an earlier one, and trailing newlines are dropped.
- After saving, the `hook-head` folder holds one `.txt` file for each repository and no draft, and nothing is written inside a repository.
- A file that holds nothing, or only blanks, reads as no commit.
- A data folder that cannot be made gives an error from `save`, and `load` then gives none.

They run against a folder under the system's temporary folder, so they do not touch the real data folder.

Left unprotected: that a reader never sees half a file during the rename, the case of two hooks writing at once, and the choice of `load` to hide a read error as `None`. No integration test runs the stop or session-start hooks against this module.

## Gotchas

- `load` hides read errors: an unreadable file looks like "nothing judged yet", so the hook may order a sync again.
- `save` can fail, for example when a file sits where the data folder should be. The caller gets an error, and the hook can then repeat its order on the next turn.
- The file is plain text with one commit, trimmed on both sides. A file with only blanks counts as no commit.
- The temporary draft name is fixed per repository. Two hooks saving at once for the same repository could collide on it.

## See also

- [[_index]]
- [[cw-core]]
