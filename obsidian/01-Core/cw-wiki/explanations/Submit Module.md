---
tags: [core, cw-wiki, module]
---

# Submit Module

> Taking what an agent wrote for a note, one check after another.

## Source

- `crates/cw-wiki/src/explanations/submit.rs` — module `cw_wiki::explanations::submit`

## How it works

1. `approve_keeping_by` in [[Explanations Module]] calls `agent_name`.

## Items

- `fn review_section(kind: NoteKind, written: &Written, issues: &mut Vec<String>)` — what is wrong with the text for one section, before it is woven in.
- `pub(super) fn agent_name(model: Option<&str>) -> String` — the name an agent gave itself, fit to be stored and shown.
- `struct Review<'a>` — A submission and the note it is for, as the checks read them.
- `pub fn submit(root: &Path, path_or_name: &str, submission: &Submission) -> Result<Outcome>` — take what an agent wrote for the note at vault path or name `path_or_name`: check it, weave it into the note, save its pictures and record what it was written from. See `Outcome` for what can come of it. The search index is the caller's to refresh after `Saved`.
- `check_base` — the note as it is on disk, when the agent wrote from it and the code under it has not changed since the last sync; else the answer to send.

And 1 more private item with no comment.

## Depends on

- [[Explanations Module]] — uses `MAX_READ`, `MAX_SECTION_WORDS`, `Outcome`, `Submission`
- [[NoteKind]] — uses `NoteKind`, `agent_sections`, `explainable`, `fact_fences`
- [[cw-illustrate]] — uses `MAX_PICTURES`, `review`, `serialize_pictures`
- [[VaultMeta]] — uses `load_for_change`, `registry`, `save`
- [[Explanation Module]] — uses `Woven`, `weave`
- [[Manifest Module]] — uses `Explained`, `body_hash`
- [[Note Module]] — uses `TESTS_SECTION`, `split`
- [[Proposal Module]] — uses `Offer`, `create_agent`

## Used by

- [[Explanations Module]] — from `approve_keeping_by`

## Tested by

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`
- and 3 more

```sh
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[cw-wiki]]
