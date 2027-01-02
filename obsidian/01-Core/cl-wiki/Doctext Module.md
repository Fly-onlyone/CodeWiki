---
tags: [core, cl-wiki, module]
---

# Doctext Module

> From a doc comment to text that may stand in a note.

## What it does

Cleans doc comments from source code so they can be pasted into a wiki note. A comment may hold a heading, a doctest, a rustdoc link or a Javadoc tag. A note has stricter rules, and the linter refuses a whole run that breaks them: headings only from the template, no Markdown links, no tags, and no code span that looks like a file with a line number. Every function here returns text that keeps those rules, whatever the comment holds.

## Source

- `crates/cl-wiki/src/doctext.rs` — module `cl_wiki::doctext`

## How it works

There are three public ways to take text from a comment.

- `first_sentence` takes the first paragraph, cleans it with `clean_inline`, cuts at the first sentence end, and closes it with `ensure_period`. It is the one-line summary of an item.
- `doc_body` gives the whole comment for a note. With `after_first_sentence` it leaves the summary out, for a note whose summary already is that sentence.
- `item_text` gives a comment as the text of one list item. Paragraphs run on as one, nested lists follow as indented items, and code blocks are dropped.

`doc_body` and `item_text` both call `blocks`. It reads the comment line by line into parts: running text, a label, a list, a code block or a table. A heading such as `# Errors` becomes a label, since a note takes headings only from its template; `underline` does the same for a heading written with an underline on the next line. `push_tag` and `doc_tag` turn Javadoc and JSDoc tags such as `@param` and `@returns` into list items, and drop the tags that say nothing, with their following lines. `push_body` handles table rows, list items and paragraph lines. `clean_line` then runs `inline_tags` and `clean_inline` over each line, and rewrites any code span that would read as a line reference.

`clean_inline` keeps code spans as written. It turns rustdoc links into plain text, and Markdown links keep only their text. It defuses wikilink brackets, drops a `#` that would read as a tag, and squeezes whitespace.

## Items

- `pub(crate) fn ensure_period(text: &str) -> String` — close `text` with a period unless it already ends a sentence.
- `pub fn clean_inline(text: &str) -> String` — make doc-comment text safe to place in a note: rustdoc links become code, Markdown links keep only their text, and wikilink brackets are defused.
- `fn first_paragraph(doc: &str) -> String` — first paragraph of a doc comment, as one cleaned line.
- `fn sentence_break(paragraph: &str) -> Option<usize>` — index of the end of the first sentence, if the paragraph has more than one.
- `pub fn first_sentence(doc: &str) -> String` — first sentence of a doc comment, ending with a period.
- `enum Block` — one part of a doc comment.
- `const RUSTDOC_FENCE_WORDS: [&str; 6]` — words rustdoc puts after a code fence that say how to test the block, not what language it is in.
- `fn list_item(line: &str) -> Option<(String, &str)>` — the marker and the text of a list item, when `line` starts one.
- `fn doc_tag(line: &str) -> Option<String>` — A Javadoc or JSDoc tag line as a list item, or `None` for a tag that says nothing about what the code does (`@author`, `@since`).
- `fn inline_tags(line: &str) -> String` — ''X'' and ''X'' become code spans, and ''' tags become backticks.
- `fn blocks(doc: &str, language: Language) -> Vec<Block>` — private function, returns `Vec<Block>`; called by `doc_body`, `item_text`.
- `fn fence_language(word: &str, language: Language) -> &str` — the language a code fence of a comment names, `word`, as a note shows it; a fence that names none is in the language of the code around it.
- `fn underline(out: &mut Vec<Block>, line: &str, open: bool) -> bool` — the underline of a heading written on the line above: that line becomes a label. True when `line` was one.
- `fn push_tag(out: &mut Vec<Block>, line: &str, skipping: &mut bool, open: &mut bool)` — A line of a comment that starts with `@`: a tag that is kept becomes an item of the list above it, one that is left out takes its following lines with it.
- `fn push_body(out: &mut Vec<Block>, line: &str, open: &mut bool)` — A line of running text: a table row, a list item, or a line of a paragraph or of the list item above it.
- `fn clean_line(text: &str) -> String` — A line of comment text, safe in a note: links and tags cleaned, and no code span that the linter would read as a file with a line number.
- `pub fn doc_body(doc: &str, language: Language, after_first_sentence: bool) -> String` — whole text of a doc comment for a note: its paragraphs, lists and code blocks, in order. With `after_first_sentence`, the first sentence is left out, for a note whose summary already is that sentence.
- `pub fn item_text(doc: &str, language: Language) -> String` — A doc comment as the text of one list item: its paragraphs run on as one, its own lists follow as nested items, and its code blocks are left out. Lines after the first are indented by two spaces, under the item.

## Depends on

- [[Lint Module]] — uses `is_line_ref`
- [[Language]] — uses `Language`

## Used by

- [[cl-wiki]] — from `render_crate`, `render_integration`, `render_module`, `render_pattern`
- [[Opening Module]] — from `opening`
- [[Explain Module]] — from `items`

## Tested by

9 tests inline in `crates/cl-wiki/src/doctext.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --lib doctext::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

Inline tests in the module hold its promise that cleaned text always obeys the note rules:

- a comment is cut into sentences, and the summary ends with a period;
- links, wikilink brackets and stray tags are cleaned from inline text, while code spans keep their brackets and `#`;
- the whole comment can be taken, with or without its first sentence;
- a heading in a comment, written with `#` or underlined, becomes a label, never a heading of the note;
- lists and code blocks are kept, a checklist box is dropped, hidden doctest lines of a Rust block are dropped, and a fence the comment never closes is closed;
- no code span reads as a file with a line number, and an unpaired backtick becomes an apostrophe;
- an untagged block in a Go comment gets the language of the source;
- Javadoc and JSDoc tags become list items, and `@author` and `@since` with their following lines are dropped;
- a comment as one list item runs its paragraphs on, nests its lists and drops a label that stands over only an example.

One larger test reaches the module on purpose. The pipeline test of a module note feeds a Rust module comment with a heading, a hidden doctest line and a code span holding an address with a port. It checks that the note shows a label, the doctest without its hidden line, and the address without backticks.

The other large tests (the rest of the pipeline, moves and removals of notes, test-suite notes, JavaScript and Python units, health, agent docs, decisions) reach this module only because they generate and lint whole vaults. They would fail if a doc comment put a forbidden heading or link into a note, but they name no doctext rule.

Unprotected: the abbreviation list in the sentence cut, and tables.

## Gotchas

- Tags with no value for a reader, such as `@author` and `@since`, are dropped, with the lines that follow them.
- A fence labelled `mermaid` becomes `text`, because the app would draw a diagram and diagrams belong in a flow note.
- An unlabelled fence takes the language of the source: `rust`, `go`, `kotlin`, `c` or `cpp`. In a Rust comment, rustdoc words such as `no_run` or `ignore` also mean `rust`.
- `sentence_break` skips `e.g.`, `i.e.` and `etc` and anything inside backticks. A sentence that ends in another abbreviation is cut early.
- A Python doctest block runs until the next blank line.
- A fence or doctest that the comment never closes is closed at the end, so it cannot swallow the rest of the note.
- A code span that reads as a line reference, such as an address with a port, loses its backticks. An unpaired backtick becomes an apostrophe.

## See also

- [[_index]]
- [[cl-wiki]]
