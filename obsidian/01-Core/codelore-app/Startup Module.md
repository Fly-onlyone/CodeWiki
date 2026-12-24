---
tags: [core, codelore-app, module]
---

# Startup Module

> Which repository the app opens when it starts.

## What it does

This module decides what the CodeLore app does at the start: which repository to open, and whether to show a window at all. It reads the command line, picks a folder in a fixed order, and keeps the list of repositories the user opened recently, newest first.

The order protects the user from a bad guess. A folder given on the command line is opened as given. The working folder counts only when it looks like a repository, because a Start menu shortcut can start the app in the user's profile, and opening that would index whatever is in it. After these comes the repository opened last, while its folder still exists. If none applies, the app opens no repository and Home offers to open a folder.

The command line is `codelore-app [--tray] [<folder> [<view>]]`. Flags may stand anywhere. An unknown flag is dropped and never taken for a folder or a view. Another small setting here says whether the app starts on the wiki map of the repository it opens instead of Home. The same rules serve a second launch of the app, which hands its folder to the running one.

## Source

- `crates/codelore-app/src/startup.rs` — module `codelore_app::startup`

## How it works

`launch` parses the command line once (kept in a `OnceLock`). `parse_args` marks `--tray`, drops unknown `--` flags with a warning, and takes the first two other arguments as the folder and the view.

`repo` chooses the folder with `choose`, in this order: the argument if not empty; the working folder if `looks_like_repo` says yes; the repository saved as last, if its folder still exists. `looks_like_repo` accepts a `.git` entry (folder or file) or a CodeWiki vault with its manifest folder.

`remember` runs when a repository is opened: it saves the path as last and moves it to the front of the recent list (`touched`), capped at 50 entries. `keep_recent` removes folders that are no longer registered, and writes only if something changed. The lists live as one setting through [[Prefs Module]], one folder per line.

`named_repo` is used for a second launch. It makes the folder a full path against that launch's working folder, so the running app, which has its own working folder, can read it. See [[Instance Module]].

`open_last` and `set_open_last` store whether to start on the wiki map instead of Home.

## Items

- `pub struct Launch` — what the command line asks for.
- `fn parse_args(args: impl IntoIterator<Item = String>) -> Launch` — read the arguments after the program's name. An argument that starts with `--` is a flag, and one this version does not know is left out: a flag is never taken for a folder, which the backend would index.
- `pub fn launch() -> &'static Launch` — what this process was started with.
- `pub fn named_repo(arg: Option<&str>, cwd: Option<&Path>) -> Option<String>` — the folder a launch with the argument `arg` from the working folder `cwd` names, as a full path: the argument, or the working folder when it looks like a repository. This is what a second launch hands to the running app, which has another working folder and so cannot read a relative path.
- `const LAST_REPO: &str` — the setting that remembers the repository opened last.
- `const RECENT_REPOS: &str` — the setting that holds the recent list, one folder per line.
- `const RECENT_CAP: usize` — how many folders the recent list keeps.
- `const OPEN_LAST: &str` — the setting that says whether the app starts on the wiki map of the repository it opens, rather than on Home.
- `pub fn open_last() -> bool` — whether the app starts on the wiki map of the repository it opens. Off until the user turns it on.
- `pub fn set_open_last(on: bool)` — public function; called by `AppView::run_action_with`.
- `pub fn looks_like_repo(dir: &Path) -> bool` — whether `dir` looks like a repository: it holds `.git` (a folder, or a file in a git worktree or submodule) or a CodeLore vault.
- `fn choose(arg: Option<String>, cwd: Option<PathBuf>, last: Option<String>) -> Option<String>` — the folder to open, from the first argument, the working folder and the repository opened last, in that order.
- `pub fn repo() -> Option<String>` — the folder to open at startup, if any.
- `pub fn remember(path: &str) -> Vec<String>` — remember `path` as the repository to open next time, and put it first in the recent list. Returns the recent list.
- `pub fn recent() -> Vec<String>` — the folders of the repositories opened in the app, newest first.
- `pub fn keep_recent(registered: &[&str]) -> Vec<String>` — drop from the recent list every folder that is not `registered`, and return what is left. The setting is written only when it changes.
- `fn parse(text: &str) -> Vec<String>` — the recent list in the setting's text: one folder per line.
- `fn touched(mut list: Vec<String>, path: &str) -> Vec<String>` — `list` with `path` moved, or added, to the front.
- `fn pruned(list: &[String], registered: &[&str]) -> Vec<String>` — the folders of `list` that are `registered`, in the same order.

## Depends on

- [[Prefs Module]] — uses `read`, `write`
- [[cl-core]] — uses `VAULT_DIR`
- [[Vault Meta Module]] — uses `exists`

## Used by

- [[codelore-app]] — from `assemble`, `listen`, `main`, `open_startup_view`
- [[Instance Module]] — from `acquire`, `new`
- [[Repos Module (app)]] — from `reach`

## Tested by

9 tests inline in `crates/codelore-app/src/startup.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app startup::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/startup.rs` run the choice of the folder and the handling of the lists on real scratch folders under the system temp folder, which each test removes. They hold:

- What looks like a repository: a `.git` folder, a `.git` file as in a worktree or submodule, or a vault with its manifest folder, also the old `.codewiki` one. A plain folder, or an `obsidian` folder alone, does not.
- The order of the choice: an argument is used as given, even if it does not exist, and an empty one counts as none. The working folder counts only if it is a repository. The last repository counts only while its folder exists. With nothing, no folder is chosen.
- Arguments: flags may stand anywhere, `--tray` alone is valid, an unknown flag and the old `--illustration` flag are never a folder or a view, and an empty folder leaves the view.
- A second launch names its folder in full: a relative path is read from that launch's working folder, and with no argument only a repository working folder counts.
- The recent list: opening moves a folder to the front once and keeps the list at its cap; unregistered folders are dropped in order; and the text form is one folder per line.

The app tests in `crates/codelore-app/src/app/tests.rs` check how the app uses such a recent list, with lists of their own: the Open Recent menu shows only registered projects, newest first, without the open one, and no more rows than the tray. They do not call this module.

Unprotected: the reading and writing of the settings through `remember`, `recent`, `keep_recent` and `open_last`, the `OnceLock` of `launch`, and the real process arguments. Nothing checks that the app uses these rules in the right place at start.

## Gotchas

- An unknown flag is never taken as a folder. Otherwise the backend would index something like `--foo`.
- The working folder is ignored unless it looks like a repository. A Start menu shortcut once pointed at the user's profile, and opening it would have indexed everything in it.
- An argument is used as given, even if it does not exist. Only the last-opened path is checked for existence.
- Open the last repository is off until the user turns it on, and Home still shows when that repository has no wiki.
- `--tray` starts with no window; Windows autostart passes only that flag.

## See also

- [[_index]]
- [[codelore-app]]
