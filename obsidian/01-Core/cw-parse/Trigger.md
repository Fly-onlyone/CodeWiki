---
tags: [core, cw-parse]
---

# Trigger

> An event under `on:`.

## Source

- `crates/cw-parse/src/actions.rs` — definition of `Trigger`

## Items

Declared as `pub struct Trigger`.

## Used by

- [[Actions Module]] — from `trigger_of`, `triggers_of`
- [[Ci Module (render)]] — from `trigger_line`
- [[Workflow]] — from `Workflow`

## Tested by

40 tests inline in `crates/cw-parse/src/actions.rs`.

- [[Tests of codewiki (hook.rs)]] — `crates/codewiki/tests/hook.rs`
- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`
- and 5 more

```sh
cargo test -p cw-parse --lib actions::tests::
cargo test -p codewiki --test hook
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[Actions Module]]
