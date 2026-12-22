---
tags: [core, cl-update, module]
---

# Swap Module

> Replacing the files of an installation, and undoing it.

## What it does

Replaces the files of a running installation with the files of a new, unpacked package, and can undo that if anything goes wrong. Windows lets a running program be renamed but not overwritten, so every change is a rename inside the installation folder. A journal file, `.update\swap.json`, records each rename before it is made. If the app crashes or the power fails mid-swap, the next start reads the journal and puts everything back.

## Source

- `crates/cl-update/src/swap.rs` — module `cl_update::swap`

## How it works

`swap` lists the entries of the staged package (minus `install.ps1` and `install.cmd`) and goes through them in name order. For an entry that already exists in the installation, it first plans a move to `<name>.old` (or `.old2`, `.old3` when an older copy is still in use, picked by `old_name`). Then it plans a move of the new entry into place. Each move is appended to the journal and written to disk, and only then made with `rename_patiently`. On the first failure `undo` reverses the moves from last to first. If that works, the journal is deleted and the error ends with "nothing was changed". If some move cannot be undone, the journal stays and the error says the next start of CodeLore will try again. On success `close_journal` deletes the journal.

`recover_and_clean` runs when the app starts. It undoes an unfinished journal, then walks the installation. A `.old` entry whose current file exists is deleted. One without it is renamed back, unless it is a program under CodeWiki's old names (`LEGACY_PROGRAMS`), which is deleted: CodeWiki 0.10's updater sets those aside, and one put back would be a CodeWiki program in a CodeLore installation. It then deletes the `.update` folder and the old graphics-card worker folder `cuda`. `leftovers` lists what is still to delete, for the UI.

## Items

- `const NOT_INSTALLED: [&str; 2]` — files of a package that are not installed: the installer itself.
- `const ATTEMPTS: u32` — A file that was just written, or a program that just ended, can be held by Windows Defender or the search indexer for a moment. Try this many times, this long apart (as `uninstall.ps1` does).
- `fn journal_path(install: &Path) -> PathBuf` — private function, returns `PathBuf`; called by `close_journal`, `recover_and_clean`, `swap`, `write_journal`.
- `fn write_journal(install: &Path, journal: &Journal) -> Result<(), String>` — private function, returns `Result<(), String>`; called by `close_journal`, `swap`.
- `fn rename_patiently(from: &Path, to: &Path) -> std::io::Result<()>` — private function, returns `std::io::Result<()>`; called by `recover_and_clean`, `swap`, `undo`.
- `fn close_journal(install: &Path)` — mark the swap as finished: delete its journal. While the journal exists, the next start undoes the moves it lists, so one that cannot be deleted (a scanner may hold a new file for a moment) is emptied instead, and tried again for a while before giving up.
- `const OLD_CUDA_DIR: &str` — the folder and program of the removed graphics-card embedding worker, as CodeWiki installed them: no CodeLore package ever held it.
- `fn remove(path: &Path) -> std::io::Result<()>` — private function, returns `std::io::Result<()>`; called by `old_name`, `recover_and_clean`.
- `fn old_name(install: &Path, name: &str) -> Result<PathBuf, String>` — `<name>.old`, or `.old2`, `.old3`… when an older one is still in use (a program from two updates ago that has not ended).
- `fn undo(moves: &[Move]) -> Vec<String>` — undo `moves` from the last to the first. A move whose target is gone or whose source is back already is skipped, so this can run again after a crash. Returns the moves that could not be undone.
- `pub fn swap(install: &Path, stage: &Path) -> Result<(), String>` — move every entry of `stage` into `install`, renaming what it replaces to `<name>.old`. On the first failure every step is undone and the installation is as it was.
- `pub fn recover_and_clean(install: &Path) -> Vec<String>` — run when the app starts. Undo a swap that was cut short, then delete the `.old` files left by a finished one and the `.update` folder. A `.old` file whose replacement is missing is put back instead, except a program under CodeWiki's names (`crate::LEGACY_PROGRAMS`): CodeWiki 0.10's updater sets those aside when it installs CodeLore, and one put back would be a CodeWiki program in a CodeLore installation. Returns what it did, for the log; files still in use are left for the next start.
- `pub fn leftovers(install: &Path) -> Vec<String>` — what `recover_and_clean` has still to delete: the `.old` entries and the `.update` folder, by name. A program that is still running cannot be deleted, so right after an update the app it replaced is usually left.
- `fn is_legacy_program(name: &str) -> bool` — whether `name` is one of CodeWiki's programs, in any case.
- `fn replaced_name(file_name: &str) -> Option<&str>` — for `codelore.exe.old` or `codelore.exe.old2`, the name it replaced.

And 5 more private items with no comment.

## Depends on

- [[cl-update]] — uses `LEGACY_PROGRAMS`, `UPDATE_DIR`
- [[Key]] — uses `path`

## Used by

- [[cl-update]] — from `install`
- [[codelore-app]] — from `start_updates`

## Tested by

11 tests inline in `crates/cl-update/src/swap.rs`.

- [[Tests of legacy-names]] — `crates/legacy-names/tests/shims.rs`

```sh
cargo test -p cl-update --lib swap::
cargo test -p legacy-names --test shims
```

## What the tests protect

The inline tests build a fake installation and a fake staged package in a temporary folder and compare whole-folder snapshots. They hold these promises:

- A swap replaces every file, keeps each old one aside as `.old`, installs files new in the release, and leaves out the installer. It closes its journal. The next start deletes what was set aside, and the `.update` folder with it.
- The programs under the old CodeWiki names are replaced like any other file, and their `.old` copies are deleted at the next start.
- A stale `.old` file does not block a swap.
- An emptied journal means a finished swap: the next start does not undo it.
- A swap cut short, with moves recorded and one not made, is undone at the next start and the folder is as before.
- A CodeLore `.old` file whose replacement is missing is put back. A CodeWiki program set aside, including numbered copies and other letter case, is deleted and never put back.
- On Windows, a file held open with no sharing makes the whole swap fail, the installation returns to what it was with the message "nothing was changed", the journal is gone and the staged package stays.
- The old graphics-card worker folder is removed only when it holds the worker program. A folder of that name without it is left alone.
- Names of old files are told from similar names.

The legacy-names shim tests do not run the swap; they reach this crate only through the version parse.

Unprotected: the `.old2` and later names made by a swap, a journal that cannot be undone and stays for the next start, an unreadable journal, the repeated rename attempts, and a journal that cannot be deleted at close.

## Gotchas

- A step is recorded before it is made. `undo` skips a step whose target does not exist or whose source is back, so a recorded but unmade step is harmless and `undo` can run again after a crash.
- `rename_patiently` tries 20 times, 250 ms apart, because Defender or the search indexer may hold a file for a moment. A swap can therefore wait several seconds before it fails.
- If the journal cannot be deleted, `close_journal` empties it instead. An empty journal means "finished", so `recover_and_clean` only removes it. A non-empty journal would roll back a good update.
- Right after an update the `.old` files of running programs cannot be deleted. They stay until the next start.
- A `.old` file of a CodeWiki program is deleted even when its replacement is missing. Other `.old` files are put back in that case.
- The `cuda` folder is removed only if it holds `codewiki-embed-cuda.exe`. A folder of that name without the worker is left alone.
- A file held open with no sharing makes the whole swap fail and roll back. The staged package stays for another try.

## See also

- [[_index]]
- [[cl-update]]
