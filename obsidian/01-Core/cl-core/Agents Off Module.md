---
tags: [core, cl-core, module]
---

# Agents Off Module

> The list of folders closed to coding agents.

## What it does

Lets a user close chosen folders to coding agents. In a closed folder, CodeLore's session-start hook stays silent and its MCP tools refuse. One tool is left there: `open_project`, for another folder. One JSON file in the data directory (`agents-off.json`) holds the list. The MCP bridge, the hook, the command line (`codelore agents`) and the desktop app all read and change it through this module, so they agree on what is closed.

## Source

- `crates/cl-core/src/agents_off.rs` — module `cl_core::agents_off`

## How it works

`load` reads the file. A missing file is an empty list. A file that cannot be read, cannot be parsed, has another version number, or holds a non-absolute entry is an error.

Matching is done on path components, not text. `forms` gives up to two spellings of a path: as written after `normalize`, and as the disk has it (links followed, the Windows `\\?\` prefix removed by `strip_verbatim`). Components are lower-cased on Windows. `covering` finds an entry that equals the path or is its parent. `blocking` adds the other direction: an entry lying inside the folder gives `Block::Contains`, because indexing the folder would index the entry's code. A covering entry is reported first as `Block::Covered`. Where one side is a network path, `blocking_by_identity` compares the folders on disk as well, because `\\localhost\D$\work` and `D:\work` are one folder that no spelling ties together.

`add` skips a folder already covered and returns `Added::CoveredBy`. `remove` takes off only an exact entry; a folder covered only by a listed parent returns `Removed::CoveredBy` and nothing is written. `save` writes a temporary file and renames it, so a reader never sees half a list. `reset` overwrites even a broken file.

`refusal`, `repo_refusal` and `unreadable` build the fixed messages an agent or user sees. The refusal for a session's own folder tells the agent to stop calling CodeLore tools, and ends with `EXCEPTION`, the one sentence about `open_project` that the tool's description, the server's instructions and the skills repeat.

## Items

- `pub const FILE: &str` — name of the list file inside the data directory.
- `pub enum Added` — what `add` did.
- `pub enum Removed` — what `remove` did.
- `pub fn file(data_dir: &Path) -> PathBuf` — path of the list file.
- `pub fn load(data_dir: &Path) -> Result<Vec<PathBuf>>` — the listed folders. A missing file is an empty list; a file that cannot be read or understood is an error, and so is an entry that is empty or not absolute: `""` would cover every folder and `"secret"` would mean a different folder to each reader.
- `pub fn normalize(path: &Path, base: &Path) -> PathBuf` — make `path` absolute (relative paths are joined to `base`), resolve `.` and `..` without touching the disk, and drop any trailing separator. A path that joining leaves relative (on Windows a drive without a root, `D:secret`) is resolved by the system first, against the process's folder on that drive. Only when the system cannot do that, for a path with a NUL in it or one too long for it, is the result still relative; the backend cannot open such a path either, and `load` and `add` refuse it.
- `pub fn covering(entries: &[PathBuf], path: &Path) -> Option<PathBuf>` — the listed entry that is `path` or a parent of it, if any. Both sides are compared as they are on disk (links followed) when they exist, and as written otherwise. Windows ignores case. `path` must be absolute.
- `pub enum Block` — why coding agents get no CodeLore in a folder.
- `pub fn blocking(entries: &[PathBuf], path: &Path) -> Option<Block>` — whether `entries` keep coding agents out of `path`: an entry that covers it comes first, then one inside it. Compared as `covering` compares, so `D:\work\client` neither holds `D:\work\clients\x` nor lies in it. Where one side is a network path, the folders themselves are compared too, since `\\localhost\D$\work` is `D:\work`. `path` must be absolute.
- `fn blocking_by_identity(entries: &[PathBuf], path: &Path) -> Option<Block>` — `blocking` for a network path, which no spelling ties to the folder on this computer's drive: whether a folder above `path` is an entry on disk, or one above an entry is `path`.
- `fn is_network(path: &Path) -> bool` — whether `path` leads over the network, as written or behind a mapped drive.
- `pub const EXCEPTION: &str` — the one thing an agent may still do in a folder kept from coding agents, as the refusal, the tool's description, the server's instructions and the skills of both plugins say it.
- `pub fn refusal(entry: &Path) -> String` — what an agent is told when a folder of its session is kept from coding agents: `entry` is the listed folder that keeps it out.
- `pub fn repo_refusal() -> &'static str` — what an agent is told when only the repository a tool names is kept from coding agents. It names no path, so it tells nothing about the folder.
- `pub fn unreadable(file: &Path) -> String` — what the MCP bridge, the command line and the app say when the list (`file`) cannot be read.
- `pub fn add(data_dir: &Path, folder: &Path) -> Result<Added>` — add `folder` to the list unless a listed folder already covers it.
- `pub fn remove(data_dir: &Path, folder: &Path) -> Result<Removed>` — take `folder` off the list. A folder that only a listed parent covers is left alone.
- `pub fn reset(data_dir: &Path) -> Result<()>` — write an empty list over whatever the file holds, even a broken file.
- `fn forms(path: &Path) -> Vec<Vec<String>>` — the component lists a path can be compared by: as written (normalized), and as the disk has it when the path exists and that differs.
- `fn components(path: &Path) -> Vec<String>` — private function, returns `Vec<String>`; called by `forms`.

And 5 more items.

## Depends on

- [[Error]] — uses `external`, `invalid`, `io`
- [[Error Module]] — uses `Result`
- [[Paths Module]] — uses `strip_verbatim`

## Used by

- [[Guard Module]] — from `direct_path`, `find_by_path`, `hide_repos`, `repo_arg`
- [[codelore-app]] — from `keep_agents_out`, `let_agents_in`, `run_agent_settings_action`
- [[Bridge Module]] — from `listed_folders`, `session`, `session_is_kept`
- [[Tool Use Module]] — from `edit_facts`, `other_project_hook`
- [[Bridge]] — from `call`, `screen`
- [[Agents Module]] — from `run`
- [[Home Module]] — from `kept_by`
- [[Agents Module (settings_view)]] — from `read_agents_off`

## Tested by

15 tests inline in `crates/cl-core/src/agents_off.rs`.

- [[Tests of codelore-mcp]] — `crates/codelore-mcp/tests/kept_folder.rs`
- [[Tests of codelore]] — `crates/codelore/tests/agents.rs`, `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cl-core --lib agents_off::
cargo test -p codelore-mcp --test kept_folder
cargo test -p codelore --test agents
cargo test -p codelore --test plugins
```

## What the tests protect

Two layers of tests reach this module.

The inline tests use temporary folders and check the matching rules:

- An entry covers itself and everything below it. Case, separators and a trailing slash do not matter on Windows, and a sibling that shares a name prefix is not covered.
- A folder that holds an entry is blocked too, and a covering entry is named before one inside.
- A drive root holds every entry on its drive and covers only that drive. Relative and drive-relative paths are made absolute. A linked folder matches its target (those tests quietly stop when the system cannot make a junction).
- A missing file is an empty list. A broken file is an error, `add` and `remove` leave it byte for byte as it is, and only `reset` clears it.
- Adding, loading and removing round trip, and the fixed refusal texts are exact.

The end to end tests run the real `codelore agents` command in its own data folder, with the machine's variables removed. They check `off`, a second `off`, `on`, `on` for a child of a listed parent (exit 1, the parent still covers it), status for a folder that holds a listed one, a failed write that says what failed, and a broken list reported by every subcommand and left alone.

One plugin test ties the two refusal texts to the skill and agent texts of both plugins. Reword a refusal or `EXCEPTION` and it fails until the plugin texts follow. A test of the bridge holds its own texts to the same sentence.

What they leave unprotected: the hook and app that read the list. That the bridge treats an unreadable list as closed is held by its own tests, see [[Bridge]].

## Gotchas

- Fail closed: callers treat a list that cannot be read as "tools off", never as "nothing listed". `reset` is the way out.
- An empty entry would cover every folder, and a relative one would mean different folders to different readers, so `load` rejects both.
- `D:\work\client` does not cover `D:\work\clients\x`; comparison is by whole components.
- `normalize` does not touch the disk, but `covering` does call `canonicalize` for existing paths. A symlink to a closed folder is closed too.
- `covering` and `blocking` need an absolute path. Only `blocking` knows a folder by its network path.
- Removing a subfolder of a closed parent does not open it. Remove the parent entry.
- `refusal` and `repo_refusal` texts are asserted exactly in tests, and the plugin texts must carry a matching sentence. Change them with care: agents read them.

## See also

- [[_index]]
- [[cl-core]]
