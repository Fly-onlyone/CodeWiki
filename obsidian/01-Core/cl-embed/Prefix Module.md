---
tags: [core, cl-embed, module]
---

# Prefix Module

> The text some embedding models expect before a query and before a document.

## What it does

Some embedding models were trained with a short instruction in front of the text, and a different one for a search question than for a document. Leave it out and the model still answers, but finds less. This module keeps a table of known model families and what each wants. It matches by model name, so the same rule applies whichever server serves the model.

## Source

- `crates/cl-embed/src/prefix.rs` — module `cl_embed::prefix`

## How it works

`RULES` holds six families: gemma, qwen3, nomic, mxbai, bge and e5. Each `Rule` has an id, name parts, a query prefix and a document prefix. `rule` lowercases the model name and returns the first rule that `matches`. A rule matches when its first part starts a word in the name (at the start, or after a character that is not a letter or digit) and every other part appears anywhere in the name. So `bge-` plus `-v1.5` matches the bge small v1.5 models. [[OllamaEmbedder]] and [[OpenAiEmbedder]] call `rule` when they are made, put the prefix in front of each text, and add `+id` to the vector name.

## Items

- `pub struct Rule` — what one family of models wants put in front of a text.
- `pub const RULES: &[Rule]` — the known families. The first match wins.
- `pub fn rule(model: &str) -> Option<&'static Rule>` — the rule for a model name as a server gives it, if the model is known.
- `fn matches(rule: &Rule, name: &str) -> bool` — private function, returns `bool`; called by `rule`.

And 1 more private item with no comment.

## Used by

- [[OllamaEmbedder]] — from `OllamaEmbedder`, `new`
- [[OpenAiEmbedder]] — from `OpenAiEmbedder`, `new`
- [[cl-embed]] — from `named`

## Tested by

3 tests inline in `crates/cl-embed/src/prefix.rs`.

- [[Tests of cl-embed]] — `crates/cl-embed/tests/wire.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-embed --lib prefix::
cargo test -p cl-embed --test wire
cargo test -p cl-server --test embed_job
```

## What the tests protect

The inline tests pin the matching table. Each family matches the names its servers give: with a size tag, with a vendor folder in front, or with a `text-embedding-` lead. Close names that are not in the table get no rule (`bge-m3`, `text-embedding-3-small`, `granite-embedding`, `gte-modernbert-base`). A part must start a word, so `subge-small-v1.5` and `xe5-large` do not match. The qwen3 query text, with its instruction and newline, is held exactly.

The wire tests in `crates/cl-embed/tests/wire.rs` reach the module through the embedders. They check that a gemma model gets its document and query prefixes in the request, that its vector name ends in `+gemma`, that a nomic model's name ends in `+nomic` and its text starts with `search_document: `, that a retry for a too long text keeps the prefix, and that a model with no rule sends plain text.

`crates/cl-server/tests/embed_job.rs` uses stand-in embedders with no prefix rule, so it does not reach the rules.

What they leave unprotected: the prefix texts are checked exactly only for qwen3, gemma and the nomic document prefix, so a typo in the mxbai, bge or e5 text would pass. Rule order is not tested.

## Gotchas

- The first matching rule wins, so order in `RULES` matters.
- Matching is deliberately narrow. `bge-m3`, `text-embedding-3-small` and `gte-modernbert-base` get no rule, and a name like `subge-small-v1.5` does not match.
- The `+id` in the vector name is on purpose: vectors made with and without a prefix must never be compared. Changing a prefix string changes what the vectors mean without changing the name, so existing vectors would be stale.
- Each prefix comes from the model's own card. Do not edit one from memory.
- The qwen3 query prefix includes a newline.

## See also

- [[_index]]
- [[cl-embed]]
