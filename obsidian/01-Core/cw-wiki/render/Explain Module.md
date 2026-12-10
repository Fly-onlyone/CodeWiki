---
tags: [core, cw-wiki, module]
---

# Explain Module

> What a note says beyond its subject's own comment: the walk-through of what happens when the code is used, and the list of its items.

## What it does

Rules write each note from facts. Two parts of a note need more than a doc comment. One is a short numbered walk-through of what happens when the code is used. The other is the list of items with one bullet each. This module builds both from the call graph and the symbol table, with no guessing. It cannot know conditions, loops or reasons. A coding agent adds those later. The module is a private child of `render`: it imports `RenderCtx` and `lower_first` from its parent, and only `RenderCtx` calls it.

## Source

- `crates/cw-wiki/src/render/explain.rs` — module `cw_wiki::render::explain`

## How it works

`walk` picks the entry points of one note: its functions and methods that a program starts at, or that other notes call. Test code and low-confidence calls are ignored. Entry points are sorted: program starts first, then those called from the most notes, then source order. At most 5 become steps; the rest are named as more entry points. If nothing calls in, the note's own non-private functions that call something become the steps and the text says so.

Each step lists up to 6 calls in source order. Up to 2 callees that belong to the same note are described too, each only once in the whole walk. `Walk::text` turns this into numbered sentences with links to other notes, and adds a line that conditions and loops are not shown.

`items` lists the children of a note's subject, one bullet each. Public items come first, then non-private, then private ones that `walk` names or that have a doc comment. A note with fewer than 3 such items shows up to 8 of the best ranked. Source order breaks ties; at most 20 are shown and the rest are counted. A bullet starts with the signature, or the name if the signature is over 100 characters, contains a backtick or reads as a line reference. An item with a note of its own links to it. With a doc comment, the bullet holds `item_text` of it. Without one, `facts` states: visibility, kind, return type and up to 4 users.

## Items

- `const MAX_STEPS: usize` — steps of one walk-through.
- `const MAX_CALLS: usize` — calls named in one step.
- `const MAX_CALLERS: usize` — callers named for one entry point.
- `const MAX_HELPERS: usize` — functions of the note itself that a step goes on to describe.
- `const MAX_MORE: usize` — entry points named after the steps.
- `const FEW_ITEMS: usize` — items listed when the note has almost none that are not private.
- `const MAX_USERS: usize` — names given as the users of an item that has no comment.
- `const MAX_SIGNATURE: usize` — A longer signature is replaced by the item's name.
- `type Callers<'a> = Vec<(&'a Symbol, &'a str)>` — the callers of a function from other notes, each with the id of its note.
- `pub(crate) struct Step<'a>` — one step of a walk-through: a function of the note, who calls it from outside, and what it calls.
- `pub(crate) struct Walk<'a>` — what happens when the code of one note is used.
- `pub(crate) fn short_name(symbol: &Symbol) -> String` — how a reader names `symbol`: a method with its type.
- `fn name_in(symbol: &Symbol, subject: &str) -> String` — `short_name` in the note about `subject`: a method of the subject itself goes by its own name there.
- `fn in_order(items: &[(String, Option<String>)], more: usize) -> String` — `items` as `a, then b, then c`, with `and N more` for the rest. Each item is a name and, when it lives in another note, the link to that note. Neighbours in one note share its link: `a, then b (both in [[N]])`.
- `pub(crate) fn walk<'a>(ctx: &RenderCtx<'a>, note_id: &str) -> Walk<'a>` — walk through the note with `note_id`: its functions that other notes call, each with what it calls in turn.
- `const CSHARP_MODIFIERS: [&str; 17]` — words that stand before the return type of a C# method.
- `fn return_type(signature: &str, language: Language) -> Option<String>` — the type a function returns, as its signature writes it, or `None` when the signature names none or cannot be read with confidence.
- `fn label(symbol: &Symbol) -> String` — the code span an item's bullet starts with: its signature, or its name when the signature is too long to read in a list.
- `fn facts(ctx: &RenderCtx, symbol: &Symbol) -> String` — what the code alone says of an item that has no comment: how visible it is, what kind of thing, what it returns, and who uses it.
- `pub(crate) fn items(ctx: &RenderCtx, parent: &str, walk: &Walk) -> String` — the items directly inside `parent`, one bullet each, in source order: every item that is not private, and the private ones `walk` names. An item with a comment gives the whole comment; one without gives what the code says of it. Past `MAX_ITEMS` the rest is counted in a last line.

And 2 more items.

## Depends on

- [[Language]] — uses `Language`, `from_path`, `is_c_family`
- [[Repo]] — uses `calls_from`, `children_of`, `subtree_rank`
- [[Doctext Module]] — uses `first_sentence`, `item_text`
- [[RenderCtx]] — uses `RenderCtx`, `link`
- [[Lint Module]] — uses `is_line_ref`
- [[Render Module]] — uses `lower_first`
- [[Symbol]] — uses `Symbol`

## Used by

- [[RenderCtx]] — from `render_crate`, `render_module`, `render_type`

## Tested by

3 tests inline in `crates/cw-wiki/src/render/explain.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-wiki --lib render::explain::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The inline tests cover the signature reading and the call list. A test reads the type a function returns, from Rust and other signatures. Another test does the same for C functions. A further test checks that the calls of a step come out in source order. A wrong return type would show in the facts line of an item that has no comment.

The pipeline tests write whole vaults and read the module notes, so they show that a module note explains before it lists, with its walk-through and its items, in the languages the fixtures use, and that a note an agent explained keeps its agent-written sections beside these rule-made ones. They do not pin the caps on steps, calls and items, or the order of entry points. The explanation tests are about the queue, the briefs and the submit of agent text into notes of a small fixture; they do not check the walk-through or the item list.

Left unprotected: the choice of entry points, the fallback when nothing calls in, the sharing of links between neighbours in one note, the cut at 20 items, and the signature replaced by the name when it is long, holds a backtick or reads as a line reference. A change there would pass these tests.

## Gotchas

- No resolved incoming call does not mean unused. A call through a value of unknown type is not followed.
- `return_type` reads signatures of Rust, Python, C#, Go, C, C++, TypeScript, JavaScript and Kotlin. It returns nothing for unit results, for types over 60 characters or with a backtick, and for other languages.
- A signature that looks like a file and line (checked by `is_line_ref`) is replaced by the name, because the linter would refuse it.
- Constants cut their signature at the equals sign so the value is not printed.
- A Go doc comment starts with the item's own name, so that word keeps its capital letter; other comments are lowered at the first letter.

## See also

- [[_index]]
- [[cw-wiki]]
