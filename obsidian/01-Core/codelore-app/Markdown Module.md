---
tags: [core, codelore-app, module]
---

# Markdown Module

> Text preparation for the note viewer.

## What it does

A vault note is Obsidian Markdown: it has frontmatter, `[[wikilinks]]` and Mermaid blocks. The note viewer cannot show those as they are. This module rewrites a note's text into plain Markdown the viewer can draw, and makes the small link scheme the viewer uses to move between notes. It also writes the app's own fences, which stand where a diagram or a picture is drawn, and checks them when the viewer reads them back. A note is untrusted text, so a note must never be able to write such a fence itself. The module has no UI types, so unit tests cover it.

## Source

- `crates/codelore-app/src/markdown.rs` — module `codelore_app::markdown`

## How it works

`prepare_note_with` walks the note line by line, and builds new text. It takes a page `nonce`, made once for each page by `nonce`.

- Frontmatter is cut off. Its `tags:` line becomes a row of inline code right under the `# ` title.
- Each Mermaid block goes to a callback that decides what to show: a fence in the language `codelore-diagram` (`Diagram::Image`), a line saying `*Drawing diagram…*`, or the block as code.
- `link_line` turns `[[Target|Label]]` in prose into an ordinary link to `codelore://note/<encoded target>`. The part after `#` is dropped, and a trailing `/` on the label is trimmed. Code spans and fences are left alone.
- A link with no alias takes its label from `note_label`, applied to the last path part of the target: `[[_index]]` and `[[01-Core/_index]]` read "Overview", `[[_HOME]]` reads "Wiki map", as the sidebar and the tabs show them. Any other target keeps its own text. An alias always wins.
- Under each `## ` heading named in `figures`, it puts a fence in the language `codelore-figure`.

The content of each app fence is `<nonce>:<number>`, made by `block_text`. The viewer reads a fence back with `app_block`. It answers with the number only when the fence is of the asked kind and carries the page's nonce. Any other fence is code like any other. The parser reads character references and escapes into a fence's language, so no rewriting could tell a note's fence from the app's. The note cannot know the nonce.

The text view keeps the parser it got with the page's first nonce, so every later text of the same page must use that one.

`follow_link` calls `decode` to read the note name from a clicked link. The outline in the details pane is built from the headings the text view reports ([[Outline Module]]). `prepare_note` exists for tests only.

## Items

- `pub const NOTE_SCHEME: &str` — URL scheme the viewer uses for links between notes.
- `pub const DIAGRAM_BLOCK: &str` — language of the code block that stands where a drawn diagram is shown. The block holds the diagram's index among the page's diagrams, and the viewer draws that diagram in its place, at the size its scale gives it.
- `pub(crate) fn encode(value: &str) -> String` — internal function, returns `String`; called by `link_line`.
- `pub fn decode(value: &str) -> String` — decode `%XX` escapes produced by `encode`.
- `pub fn prepare_note(text: &str) -> String` — turn a vault note into Markdown the viewer can render: frontmatter becomes a tag line and `[[wikilinks]]` become ordinary links with the note scheme. Code spans and fenced blocks are left untouched.
- `pub enum Diagram` — what the viewer shows in place of one Mermaid block.
- `pub const DRAWING: &str` — line shown where a diagram is still being drawn.
- `pub const FIGURE_BLOCK: &str` — language of the code block that stands where one of a note's pictures is drawn. The block holds the picture's number among the note's pictures, and the viewer draws that picture in its place.
- `pub fn nonce() -> String` — A value the app makes for each page it prepares, and writes into the fences it adds (`DIAGRAM_BLOCK`, `FIGURE_BLOCK`). The note is untrusted, and the parser reads character references and escapes into a fence's language, so no rewriting of its text can tell a note's fence from the app's. A fence without the page's nonce is code like any other.
- `fn block_text(nonce: &str, index: usize) -> String` — what the app writes inside one of its fences.
- `pub fn app_block(kind: &str, lang: Option<&str>, value: &str, nonce: &str) -> Option<usize>` — the number a fenced block stands for, when it is a fence of the app's `kind` (`DIAGRAM_BLOCK` or `FIGURE_BLOCK`) that carries the page's `nonce`; `None` for any other block, which is code like any other.
- `prepare_note_with` — `prepare_note` with diagram support. `diagram` receives the source of each Mermaid block and says what to show in its place. `figures` are the headings of the sections that have a picture. A `FIGURE_BLOCK` is put directly under each such heading: a picture stands inside the section it explains, and the reader meets it before the text it makes easier.
- `fn link_line(line: &str) -> String` — replace wikilinks in one line of prose.

## Depends on

- [[cl-client]] — uses `encode`
- [[codelore-app]] — uses `note_label`

## Used by

- [[codelore-app]] — from `edit_view`, `follow_link`, `page_content`, `prepare_page`

## Tested by

9 tests inline in `crates/codelore-app/src/markdown.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app markdown::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests are unit tests inside `crates/codelore-app/src/markdown.rs`. They feed whole notes in and compare the text that comes out. The diagram callback is a stand-in, so no diagram is drawn. Some parse the output with the same Markdown parser and options as the text view, to see which fences it would take for the app's.

They hold these promises:

- Frontmatter is cut off and its tags become a row of inline code right under the title.
- Wikilinks in prose become note links with an encoded target. An alias gives the label, a trailing slash on the label is trimmed, and a wikilink inside inline code or a Mermaid block stays as written.
- A bare link to an overview or to the wiki map is labelled "Overview" or "Wiki map", also with a folder before it or a `#` after it, while the target stays the file. An alias wins, and a name that only ends in `_index` after a `#` is not renamed.
- A Mermaid block is replaced by an app fence when the callback says so, by the drawing line while it is being drawn, and kept as code otherwise.
- A picture fence appears directly under the heading of its section. No picture means no fence. A heading inside a code block is skipped, and a heading met twice gets one fence.
- A note cannot write the app's fences: many spellings of them are read as plain code, and a page's parser does not read the text of another page.
- `encode` followed by `decode` returns the name, also for accents and `%`.

Unprotected: a byte order mark at the start, an unclosed Mermaid block, and a bad `%` escape in `decode`. The tests use the test-only `prepare_note`, while the app calls `prepare_note_with`. How the viewer shows the output is not covered.

## Gotchas

- Wikilinks inside inline code or fenced blocks are left alone, so `[[not a link]]` in backticks stays as text.
- The nonce must be the same for every text of one page, and different between pages. A fence made with another nonce is shown as code.
- Never accept an app fence by its language alone. Always read it with `app_block`, with the page's nonce.
- A `## ` line inside a code block is code. It does not get a picture. The outline does not list it either, since the text view does not draw it as a heading.
- A heading that appears twice gets its picture only once, under the first.
- A heading in `figures` that the note lacks gets no picture.
- `decode` only reads `%XX` escapes. Text from `encode` round-trips, and a bad escape is kept as it is.
- A Mermaid block must close with a line that starts with three backticks. An unclosed block swallows the rest of the note.
- A leading byte order mark is removed before frontmatter is read.
- The inserted picture fence and tag row add blocks to the text view, so the block numbers the outline uses depend on this preparation.

## See also

- [[_index]]
- [[codelore-app]]
