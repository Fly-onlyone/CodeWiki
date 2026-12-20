---
tags: [core, cw-wiki]
---

# Report

> `Report` struct defined in `cw_wiki::generate` with 2 methods.

## What it does

`Report` is the record of one sync of the wiki. A sync writes, updates, moves and removes notes, and sets some aside for a person to decide. The report lists each of those groups by note path, counts the notes still waiting for an explanation, and holds a few totals: the lint warnings, broken down by rule, and the share of links that resolve. The command line, the MCP tool and the app all show it, so that the three tell the same story.

## Source

- `crates/cw-wiki/src/generate.rs` — definition of `Report`

## How it works

`generate_with` creates an empty report that holds the commit, and each stage of the run fills it: notes written, proposed, removed, adopted, merged, moved, kept although their subject is gone, and so on. Notes whose explanation may be behind the code go in `behind`; those their owner edited go in `behind_edited`, because an agent's text for them would only be a proposal. Notes their owner wrote that name files that are gone are sorted into `retire`, `partly_gone` or `unjudged`, and a moved file's path rewritten in such a note is listed in `repathed`.

At the end `summarize` turns the groups about gone or moved subjects into one sentence each and stores them in `summary`. It names at most five paths in a sentence and says how many more there are. A group with no notes gives no line. The sentences about retire proposals point the reader to the Review page of the CodeLore app.

While the style linter checks the drafts, each warning adds to `lint_warnings` and to a count for its rule. `lint_breakdown` then turns those counts into `lint_rules`: one entry for each rule, in the order of the rules' names, with the rule's count, up to five notes it warned about and how many more there are. A note is named once however often the rule warned about it, so the counts add up to `lint_warnings`, but the notes need not.

The report is serialised to JSON so it can travel between the backend, the MCP bridge and the command line. Newer fields have `default`, so an older saved report or an older backend still reads.

## Items

Declared as `pub struct Report`.

Members:

- `pub fn mark_approved(&mut self, paths: impl IntoIterator<Item = String>)` — record that the proposals for the notes at `paths` were approved at once: they leave `proposed`, which lists what waits, and join `approved`. A path that no proposal of this run was made for (a proposal queued earlier, or a retire proposal) is only added to `approved`.
- `fn summarize(&self) -> Vec<String>` — the lines of `Report::summary`, from what the run recorded.

## Depends on

- [[Generate Module]] — uses `KeptGone`, `LintRuleCount`, `Moved`, `notes`
- [[Explanations Module]] — uses `is_zero`

## Used by

- [[cw-wiki]] — from `assert_named_after_store`, `kept_gone`, `run`, `run_settled`
- [[Update Module (commands)]] — from `print_report`, `report_breaks_the_lint_warnings_down_one_line_a_rule`, `report_names_incomplete_notes_only_when_there_are_some`, `report_text`
- [[Moves Module]] — from `carry_moves`, `follow_units`, `rename`, `requalify_names`
- [[Service Module]] — from `run_update`, `update`, `update_in`
- [[Repos Module (api)]] — from `run_update`, `update_repo`
- [[Generate Module]] — from `generate`, `generate_with`
- [[Sync Module]] — from `Run`, `finish`
- [[Adopt Module]] — from `adopt_existing`

## Tested by

3 tests inline in `crates/cw-wiki/src/generate.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --lib generate::tests::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The tests that run a whole sync check the report as the user sees it:

- a first run writes notes and reports a link rate of one, with nothing proposed or removed, and a second run writes nothing and keeps what the first wrote;
- a note its owner edited shows up in `proposed`, and an explanation that is behind shows up in `behind`, or in `behind_edited` when its owner changed the note;
- notes moved with their subject, also when a package is renamed, are in `moved`, those with two possible ends in `possible_moves`, and those kept although their subject is gone in `kept_gone` with the reason (not committed, not saved, waiting in a retire proposal). A note nobody wrote in is in `removed`;
- the summary line about an explained note that the plan dropped;
- the counts of notes never explained and, when there are any, those that lack only the tests section;
- the template version of the report and of the vault's manifest agree.

The lint breakdown is checked on a fixture: the counts add up to the warning total, each rule names between one and five notes that end in `.md`, and a report saved before the breakdown still reads, with no rules.

The health, decisions and agent-docs suites use the sync only to build fixtures and do not read the report.

Left open: the exact wording of every summary line, the cut at five paths, the `more` count of a lint rule, and `mark_approved` for a path no proposal of the run was made for. The groups `partly_gone`, `unjudged`, `repathed`, `unlinked`, `attachments_removed` and `superseded` are not read by these suites.

## Gotchas

- A new field must carry `#[serde(default)]`, or an older backend's answer fails to read. `lint_rules` and `incomplete` are also left out of the JSON when empty or zero.
- `behind` and `behind_edited` are separate on purpose: only `behind` matches the agents' queue.
- The notes of a lint rule are capped at five, and `more` says how many were cut. The rule's `count` counts warnings, not notes.
- `summary` is made once at the end of a run; a line added by hand elsewhere would not match the three places that show it.
- The report holds no timings. How long the plan, naming, rendering and writing took goes only to the log, in one Info line at the end of `generate_with`.

## See also

- [[_index]]
- [[Generate Module]]
