---
tags: [core, codewiki, module]
---

# Agents Module

> `codewiki agents`: the folders kept from coding agents.

## Source

- `crates/codewiki/src/agents.rs` — module `codewiki::agents`

## How it works

1. `main` in [[codewiki]] calls `run`. `run` calls `data_dir` in [[Paths Module]], then `unreadable`, then `file`, then `normalize`, then `load`, then `add` (all in [[Agents Off Module]]), and 3 more.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(crate) fn run(action: AgentsAction, json: bool) -> ExitCode` — run `codewiki agents`. A list that cannot be read is reported, never overwritten, and every action then fails.

## Depends on

- [[Agents Off Module]] — uses `add`, `blocking`, `covering`, `file`
- [[codewiki]] — uses `AgentsAction`
- [[Paths Module]] — uses `data_dir`
- [[Error]] — uses `Error`

## Used by

- [[codewiki]] — from `main`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[codewiki]]
