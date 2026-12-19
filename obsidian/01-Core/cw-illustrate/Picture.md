---
tags: [core, cw-illustrate]
---

# Picture

> One picture of a note: the `## ` section it explains, and its source.

## What it does

`Picture` is one saved picture of a wiki note. It pairs the name of the note section the picture stands in with the picture's source, a short OpenUI Lang program. A note keeps its pictures as a list of these. The app draws each one inside its section.

## Source

- `crates/cw-illustrate/src/lib.rs` — definition of `Picture`

## How it works

Pictures of a note live in one file beside the note, with the extension `openui`. [[cw-illustrate]] names that file with `file_for`. `serialize_pictures` writes each picture under a line `# section: <name>`, with a blank line between. `parse_pictures` reads the file back: a marker line starts a new picture and the lines after it are its source. OpenUI Lang treats a line starting with `#` as a comment, so every picture in the file is a valid program by itself. Text before the first marker, a marker with no name, and a marker with no source are dropped. The [[Explanations Module]] builds `Picture` values when an agent submits a note, and the query and API code send them to the app.

## Items

Declared as `pub struct Picture`.

## Used by

- [[Explanations Module]] — from `Brief`, `Submission`, `pictures_of`
- [[cw-illustrate]] — from `parse_pictures`, `serialize_pictures`
- [[cw-wiki]] — from `picture`
- [[Review Module (api)]] — from `ProposalDetail`
- [[Submit Module]] — from `pictures`
- [[Query Module]] — from `NoteContent`

## Tested by

7 tests inline in `crates/cw-illustrate/src/lib.rs`.

- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`

```sh
cargo test -p cw-illustrate --lib
cargo test -p codelore --test plugins
```

## What the tests protect

An inline test holds the file format of a note's pictures. Writing and reading gives back the same pictures, each under a `# section: ` line, with a blank line between. Each picture of the file passes the check on its own. Text before the first mark, a mark with no name and a mark with no source are dropped, and no pictures give an empty file.

The submission tests in `crates/cw-wiki/tests/explanations/submit.rs` follow pictures through a submission. Pictures saved with a note stand in the order of the note's sections, and the note's record keeps the file. A picture that names a section the note lacks, a picture with an unknown component, and two pictures for one section are each refused with a line of their own, and nothing is written. When the record of a submission cannot be saved, no picture file is left behind.

The plugin tests in `crates/codelore/tests/plugins.rs` use the picture library to check that the writer's pictures reference matches it: the component names, the tones, every limit it states, and that its two examples pass the same review a submitted picture gets. A limit changed in the library without the reference fails there.

What they leave unprotected: a section name with odd characters, a source whose last line has no newline, and files edited by hand outside the tools.

## Gotchas

- The section is the heading without the two hash signs, for example "How it works".
- The file format depends on the marker `# section: `. `review` in [[cw-illustrate]] refuses any picture line that starts with it, because that line would split the file.
- Writing no pictures gives an empty string, and then no file is kept.
- Source is trimmed on write and read, so trailing blank lines do not survive.

## See also

- [[_index]]
- [[cw-illustrate]]
