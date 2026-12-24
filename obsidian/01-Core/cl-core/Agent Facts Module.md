---
tags: [core, cl-core, module]
---

# Agent Facts Module

> The owner's switch for what a coding agent's tool-use hook says about its own project.

## What it does

This module holds the owner's one switch for what a coding agent is told about its own project. When the switch is on, the tool-use hook (`codelore hook tool-use`) gives an agent a card from the wiki at its first edit of a file and a reminder of the search tools at its first search. When it is off, the hook says neither. The desktop app changes the switch and the hook reads it at every call, so a change works without restarting an agent.

## Source

- `crates/cl-core/src/agent_facts.rs` — module `cl_core::agent_facts`

## How it works

The switch is one small text file, `agents-facts.txt`, in the data folder. `allowed` reads it. The text `on`, in any case and with spaces around it, gives on. Any other text, such as `off`, gives off. A missing file gives the default, which is on. Bytes that are not text, or a folder where the file should be, are read as damaged and give off.

`save` writes `on` or `off`. It creates the data folder if needed, writes a temporary draft file, and renames it over the real file, so a reader never sees half a file.

## Items

- `pub const FILE: &str` — name of the file that holds the switch.
- `pub const DEFAULT: bool` — what the switch is when nobody chose.
- `pub fn file(data_dir: &Path) -> PathBuf` — path of the file that holds the switch.
- `pub fn allowed(data_dir: &Path) -> bool` — whether the hook may tell an agent what the wiki says about its own project: the facts of a file at its first edit, and the reminder of the search tools.
- `pub fn save(data_dir: &Path, on: bool) -> Result<()>` — let the hook speak, or stop it. Creates the data directory when it is missing and writes through a draft, so a reader never sees half a file.

## Depends on

- [[Error Module]] — uses `Result`
- [[Error]] — uses `io`

## Used by

- [[codelore-app]] — from `reload_agent_projects`, `run_agent_settings_action`
- [[Tool Use Module]] — from `own_project_hook`
- [[Settings View Module]] — from `new`

## Tested by

4 tests inline in `crates/cl-core/src/agent_facts.rs`.

- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p cl-core --lib agent_facts::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The tests in the module guard the promise that the owner never gets more than they chose. A missing file, or a data folder that does not exist yet, means on. `on` and `off` are accepted in any case with spaces. Empty text, unknown words, binary bytes and an unreadable path all mean off. A saved value reads back, the folder is created when needed, and no draft file is left behind.

The tests of the app's settings pages hold what the owner sees. The Repositories page offers the switch as "Give agents a file's wiki facts before an edit". With nothing chosen it shows the module's default, on. The page shows the state it was given, on or off, and its control asks for the opposite one. The page also says that the facts are what the wiki note says about the file.

They do not test the hook that calls `allowed`, nor that using the control in the app calls `save`, nor a failed write in `save`.

## Gotchas

- Missing means on, but damaged means off. The asymmetry is deliberate: a broken file must not widen what agents are told.
- The hook reads the file at every tool call, so keep `allowed` cheap and free of side effects.
- The file is plain text with no version, so a value other than on or off cannot be added later without turning older readers off.
- The file name `agents-facts.txt` is unchanged by the rename to CodeLore, so an existing choice stays.

## See also

- [[_index]]
- [[cl-core]]
