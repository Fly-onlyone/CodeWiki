---
tags: [core, cw-core, module]
---

# Agent Projects Module

> What coding agents may do with CodeWiki's project list.

## What it does

CodeWiki keeps a list of projects. This module holds two owner-controlled switches for what coding agents may do with that list. "Agents may open new projects" lets an agent's tool call add a folder to the list, and the `open_project` tool does so on purpose. "Agents may close projects" lets the `close_project` tool remove one. The owner flips both under Settings -> Repositories in the app. With opening off, no tool adds a folder, and the tools answer only in projects already listed.

## Source

- `crates/cw-core/src/agent_projects.rs` — module `cw_core::agent_projects`

## How it works

Each switch is one small text file in the data directory: `agents-open.txt` and `agents-close.txt`. `save_open` and `save_close` write `on` or `off` through `write`, which creates the directory, writes a draft file and renames it over the real one, so a reader never sees half a file.

The MCP bridge calls `open_allowed` and `close_allowed` at every call. Both go through `read`, which reads the file fresh each time. A change in the app therefore takes effect at once, with no agent restart.

`read` decides in three steps. No file: the default (open on, close off). Text `on`, in any letter case and with spaces around it: on. Anything else: off. That includes `yes`, an empty file and bytes that are not text.

## Items

- `pub const OPEN_FILE: &str` — name of the file for the switch that lets agents open projects.
- `pub const CLOSE_FILE: &str` — name of the file for the switch that lets agents close projects.
- `pub const OPEN_DEFAULT: bool` — what a switch is when nobody chose.
- `pub const CLOSE_DEFAULT: bool` — what a switch is when nobody chose.
- `pub fn open_file(data_dir: &Path) -> PathBuf` — path of the file for the switch that lets agents open projects.
- `pub fn close_file(data_dir: &Path) -> PathBuf` — path of the file for the switch that lets agents close projects.
- `fn read(file: &Path, default: bool) -> bool` — the switch in `file`: `default` when there is no file, `on` or `off` as the file says, and off when it is there and cannot be read or understood.
- `pub fn open_allowed(data_dir: &Path) -> bool` — whether agents may add projects to the list.
- `pub fn close_allowed(data_dir: &Path) -> bool` — whether agents may remove projects from the list.
- `pub fn save_open(data_dir: &Path, on: bool) -> Result<()>` — let agents add projects to the list, or stop them. Creates the data directory when it is missing.
- `pub fn save_close(data_dir: &Path, on: bool) -> Result<()>` — let agents remove projects from the list, or stop them. Creates the data directory when it is missing.
- `fn write(data_dir: &Path, name: &str, on: bool) -> Result<()>` — write the switch through a draft, so a reader never sees half a file.

## Depends on

- [[Error Module]] — uses `Result`
- [[Error]] — uses `io`

## Used by

- [[codewiki-mcp]] — from `close_project`, `close_project_does_not_register_a_path_to_remove_it`, `close_project_needs_a_repo`, `close_project_refuses_a_kept_folder`
- [[codewiki-app]] — from `reload_agent_projects`, `run_agent_settings_action`
- [[Settings Pages Module]] — from `new`
- [[Settings View Module]] — from `new`
- [[Bridge]] — from `call`

## Tested by

4 tests inline in `crates/cw-core/src/agent_projects.rs`.

```sh
cargo test -p cw-core --lib agent_projects::
```

## What the tests protect

The inline tests use a temporary data folder and hold the promises of the two switches:

- With no file, each switch has its own default: opening on, closing off.
- The text on and the text off are read as written, whatever the default is.
- A damaged file means off for both switches, even for opening, whose default is on. A broken file never gives an agent more than the owner chose.
- A saved switch reads back as saved, and saving one leaves the other file alone.

What they leave unprotected: the callers. No test here proves that the MCP bridge asks `open_allowed` and `close_allowed` at every call, or that the app's settings page writes the files. The draft-and-rename in `write` is not checked for a half-written file, and a missing data folder is not tested directly. Which odd texts count as off, such as `yes`, an empty file or letter case and spaces around `on`, is pinned only as far as the damaged-file test chooses its examples.

## Gotchas

- A damaged file means off for both switches, even for open, whose default is on. Only a missing file gives the default. This is deliberate: a broken file never gives an agent more than the owner chose.
- Only the exact word `on` counts. `yes` or `1` turns the switch off.
- A folder where the file should be cannot be read, so it also means off.
- Each call re-reads the file, so editing it by hand takes effect on the next agent call.
- `save_open` leaves the close file alone, and `save_close` leaves the open file alone.

## See also

- [[_index]]
- [[cw-core]]
