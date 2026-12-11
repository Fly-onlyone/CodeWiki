---
tags: [core, cw-wiki]
---

# Label

> What a command does.

## Source

- `crates/cw-wiki/src/commands.rs` — definition of `Label`

## Items

Declared as `pub(crate) enum Label`.

Members:

- `pub(crate) fn word(self) -> &'static str` — the word a note uses for the label.

## Used by

- [[Commands Module]] — from `Command`, `LABELS`, `label_of`, `label_of_line`
- [[Workflows Module]] — from `CommandLine`, `JobFacts`, `expect`, `lines`
- [[cw-wiki]] — from `job_lines`
- [[Ci Module (render)]] — from `label_words`

## Tested by

4 tests inline in `crates/cw-wiki/src/commands.rs`.

- [[Tests of codewiki (hook.rs)]] — `crates/codewiki/tests/hook.rs`
- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cw-wiki --lib commands::
cargo test -p codewiki --test hook
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[Commands Module]]
