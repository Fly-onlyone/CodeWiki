---
tags: [core, codewiki, module]
---

# Update Module (commands)

> `codewiki init` and `codewiki update`: bring the wiki up to date and report what changed.

## Source

- `crates/codewiki/src/commands/update.rs` — module `codewiki::commands::update`

## How it works

1. `run` in [[Commands Module (codewiki)]] calls `run`. `run` calls `update` in [[Service Module]], then `load` in [[Proposal Review Module]], then `approve_everything`, then `print_report`. `approve_everything` calls `approve_waiting` in [[Explanations Module]], then `open_index`, then `index_notes` (both in [[Service Module]]). `print_report` calls `report_text`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn run(root: &Path, json: bool) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `fn report_text(report: &cw_wiki::Report) -> String` — the lines `codewiki update` prints for a run.
- `fn print_report(report: &cw_wiki::Report, json: bool) -> Result<()>` — private function, returns `Result<()>`; called by `run`.
- `fn approve_everything(root: &std::path::Path) -> Vec<explanations::Decided>` — approve every proposal of the repository at `root` that waits, for the mode "approve everything", and index the notes they wrote. A proposal that cannot be approved stays for a person and is named on stderr. Returns the proposals it approved.

## Depends on

- [[Service Module]] — uses `index_notes`, `open_index`, `update`
- [[Proposal Review Module]] — uses `APPROVE_ALL_BY`, `load`
- [[Explanations Module]] — uses `Decided`, `approve_waiting`
- [[Report]] — uses `Report`, `mark_approved`
- [[Error Module]] — uses `Result`
- [[Generate Module]] — uses `LintRuleCount`

## Used by

- [[Commands Module (codewiki)]] — from `run`

## Tested by

2 tests inline in `crates/codewiki/src/commands/update.rs`.

```sh
cargo test -p codewiki commands::update::tests::
```

## See also

- [[_index]]
- [[codewiki]]
