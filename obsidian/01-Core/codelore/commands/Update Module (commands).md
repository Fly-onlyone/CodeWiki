---
tags: [core, codelore, module]
---

# Update Module (commands)

> `codelore init` and `codelore update`: bring the wiki up to date and report what changed.

## What it does

This module is the command line handler of `codelore init` and `codelore update`. It brings the wiki up to date with the code and prints a report of what was written, kept, proposed, removed and what still waits for an explanation. It is the command the project's rules tell a developer to run before a push.

## Source

- `crates/codelore/src/commands/update.rs` — module `codelore::commands::update`

## How it works

`run` calls `service::update`, which does the scan and writes the notes, and gets a report. Then it reads the proposal review mode that the app set. When the mode is approve everything, `approve_everything` approves every waiting proposal through `explanations::approve_waiting`, names any that failed on standard error (those stay for a person), and indexes the notes the approved ones wrote. The approved notes are marked in the report, so they are not counted as waiting.

`print_report` prints the report as JSON, or as the lines made by `report_text`: counts of notes, written, kept, proposed, removed and adopted; lint warnings with one line for each rule; the link resolution rate; and how many notes have facts refreshed with the explanation kept, may be behind the code, are not explained yet, or lack the tests section. It then names each queued proposal and each note that may be behind, says if a note edited by hand is behind (that one is for its owner to update), and prints the summary lines about notes whose subject is gone or moved. When something waits for an explanation it ends with a hint to run `/codelore:write-notes`. With the approve-everything mode on and text output, a last line states how many proposals were approved.

## Items

- `pub(super) fn run(root: &Path, json: bool) -> Result<()>` — internal function, returns `Result<()>`; called by `run`.
- `fn report_text(report: &cl_wiki::Report) -> String` — the lines `codelore update` prints for a run.
- `fn print_report(report: &cl_wiki::Report, json: bool) -> Result<()>` — private function, returns `Result<()>`; called by `run`.
- `fn approve_everything(root: &std::path::Path) -> Vec<explanations::Decided>` — approve every proposal of the repository at `root` that waits, for the mode "approve everything", and index the notes they wrote. A proposal that cannot be approved stays for a person and is named on stderr. Returns the proposals it approved.

## Depends on

- [[Service Module]] — uses `index_notes`, `open_index`, `update`
- [[Proposal Review Module]] — uses `APPROVE_ALL_BY`, `load`
- [[Explanations Module]] — uses `Decided`, `approve_waiting`
- [[Report]] — uses `Report`, `mark_approved`
- [[Error Module]] — uses `Result`
- [[Generate Module]] — uses `LintRuleCount`

## Used by

- [[Commands Module (codelore)]] — from `run`

## Tested by

2 tests inline in `crates/codelore/src/commands/update.rs`.

```sh
cargo test -p codelore commands::update::tests::
```

## What the tests protect

The two tests in `crates/codelore/src/commands/update/tests.rs` check the report text only. They pin down that the lint warnings are listed one line for each rule, with up to a few note names and an `and N more` tail, and that no rule means no line. They also pin down that the line about notes without a tests section appears only when there are some, and that the hint to run `/codelore:write-notes` appears when only incomplete notes wait and not when nothing waits.

They do not run `run`, the approve-everything path, the JSON output, the summary lines or the error messages, so a change in how proposals are approved or indexed is not caught.

## Gotchas

- The approval step runs only after `service::update` succeeded, and only in approve-everything mode; otherwise proposals stay queued, and a queued proposal for a hand-edited note makes the repository's CI wiki check fail.
- A proposal that cannot be approved is not an error: it prints a warning and stays for a person.
- If indexing the approved notes fails, only a warning is printed; the command still succeeds.
- The JSON output has no `Approved` line, and the human line is skipped for JSON.

## See also

- [[_index]]
- [[codelore]]
