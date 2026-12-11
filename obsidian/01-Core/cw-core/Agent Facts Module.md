---
tags: [core, cw-core, module]
---

# Agent Facts Module

> The owner's switch for what a coding agent's tool-use hook says about its own project.

## What it does

One small text file in the data directory holds it. The desktop app changes it, and `codewiki hook tool-use` reads it at every call, so a change takes effect without restarting an agent. When it is on, the hook gives an agent what the repository's wiki says about a file at the agent's first edit of it, and once reminds the agent of the search tools. Off, it says neither.

A missing file means on. A file that is there but cannot be read, or says anything but `on` or `off`, is damaged, and means off: an agent is never given more than the owner chose because a file went wrong. The API has the shape of `crate::agent_projects`.

## Source

- `crates/cw-core/src/agent_facts.rs` — module `cw_core::agent_facts`

## How it works

1. `AppView::reload_agent_projects` in [[codewiki-app]] and `own_project_hook` in [[Tool Use Module]], and 1 more, call `allowed`. `allowed` calls `file`.
2. `AppView::run_agent_settings_action` in [[codewiki-app]] calls `save`. `save` calls `file`, then `Error::io` in [[Error]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[codewiki-app]] — from `reload_agent_projects`, `run_agent_settings_action`
- [[Tool Use Module]] — from `own_project_hook`
- [[Settings Pages Module]] — from `new`
- [[Settings View Module]] — from `new`

## Tested by

4 tests inline in `crates/cw-core/src/agent_facts.rs`.

```sh
cargo test -p cw-core --lib agent_facts::
```

## See also

- [[_index]]
- [[cw-core]]
