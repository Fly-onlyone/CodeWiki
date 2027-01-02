//! Text preparation for the note viewer. No UI types, so it is unit-tested.

/// URL scheme the viewer uses for links between notes.
pub const NOTE_SCHEME: &str = "codelore://note/";
/// Language of the code block that stands where a drawn diagram is shown.
/// The block holds the diagram's index among the page's diagrams, and the
/// viewer draws that diagram in its place, at the size its scale gives it.
pub const DIAGRAM_BLOCK: &str = "codelore-diagram";

pub(crate) fn encode(value: &str) -> String {
    cl_client::encode(value)
}

/// Decode `%XX` escapes produced by [`encode`].
pub fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = value.get(i + 1..i + 3)
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Turn a vault note into Markdown the viewer can render: frontmatter becomes
/// a tag line and `[[wikilinks]]` become ordinary links with the note scheme.
/// Code spans and fenced blocks are left untouched.
#[cfg(test)]
pub fn prepare_note(text: &str) -> String {
    prepare_note_with(text, &[], "n0", |_| Diagram::Source)
}

/// What the viewer shows in place of one Mermaid block.
pub enum Diagram {
    /// The drawn diagram, by its index among the page's diagrams.
    Image(usize),
    /// A line saying the diagram is being drawn.
    Drawing,
    /// The block as code (for example when it does not render).
    Source,
}

/// Line shown where a diagram is still being drawn.
pub const DRAWING: &str = "*Drawing diagram…*";

/// Language of the code block that stands where one of a note's pictures
/// is drawn. The block holds the picture's number among the note's
/// pictures, and the viewer draws that picture in its place.
pub const FIGURE_BLOCK: &str = "codelore-figure";

/// A value the app makes for each page it prepares, and writes into the
/// fences it adds ([`DIAGRAM_BLOCK`], [`FIGURE_BLOCK`]). The note is
/// untrusted, and the parser reads character references and escapes into a
/// fence's language, so no rewriting of its text can tell a note's fence from
/// the app's. A fence without the page's nonce is code like any other.
pub fn nonce() -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    format!(
        "n{:016x}",
        std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish()
    )
}

/// What the app writes inside one of its fences.
fn block_text(nonce: &str, index: usize) -> String {
    format!("{nonce}:{index}")
}

/// The number a fenced block stands for, when it is a fence of the app's
/// `kind` ([`DIAGRAM_BLOCK`] or [`FIGURE_BLOCK`]) that carries the page's
/// `nonce`; `None` for any other block, which is code like any other.
pub fn app_block(kind: &str, lang: Option<&str>, value: &str, nonce: &str) -> Option<usize> {
    if lang? != kind || nonce.is_empty() {
        return None;
    }
    value
        .trim()
        .strip_prefix(nonce)?
        .strip_prefix(':')?
        .parse()
        .ok()
}

/// [`prepare_note`] with diagram support. `diagram` receives the source of
/// each Mermaid block and says what to show in its place.
///
/// `figures` are the headings of the sections that have a picture. A
/// [`FIGURE_BLOCK`] is put directly under each such heading: a picture
/// stands inside the section it explains, and the reader meets it before
/// the text it makes easier.
pub fn prepare_note_with(
    text: &str,
    figures: &[&str],
    nonce: &str,
    mut diagram: impl FnMut(&str) -> Diagram,
) -> String {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines: Vec<&str> = text.lines().collect();
    let mut tags = String::new();
    if lines.first().is_some_and(|l| l.trim_end() == "---")
        && let Some(end) = lines.iter().skip(1).position(|l| l.trim_end() == "---")
    {
        for line in &lines[1..=end] {
            if let Some(rest) = line.trim().strip_prefix("tags:") {
                tags = rest.trim().trim_matches(['[', ']']).to_string();
            }
        }
        lines.drain(..end + 2);
    }

    let mut out = String::with_capacity(text.len() + 64);
    let mut in_fence = false;
    let mapped = tags.split(',').any(|tag| tag.trim() == "moc");
    // The tags of a map are words of Obsidian, and its title says the rest.
    let mut tags_placed = tags.is_empty() || mapped;
    // The pictures that have their block already.
    let mut placed: Vec<usize> = Vec::new();
    // Source of the Mermaid block being collected, with its opening fence.
    let mut mermaid: Option<(String, String)> = None;
    for line in lines {
        if let Some((fence, source)) = &mut mermaid {
            if line.trim_start().starts_with("```") {
                match diagram(source) {
                    Diagram::Image(index) => out.push_str(&format!(
                        "```{DIAGRAM_BLOCK}\n{}\n```\n",
                        block_text(nonce, index)
                    )),
                    Diagram::Drawing => out.push_str(&format!("{DRAWING}\n")),
                    Diagram::Source => out.push_str(&format!("{fence}\n{source}{line}\n")),
                }
                mermaid = None;
            } else {
                source.push_str(line);
                source.push('\n');
            }
            continue;
        }
        if !in_fence && line.trim_start().starts_with("```mermaid") {
            mermaid = Some((line.to_string(), String::new()));
            continue;
        }
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            out.push_str(line);
        } else if in_fence {
            out.push_str(line);
        } else {
            // The maps CodeLore writes, in the words of the sidebar.
            let heading = mapped.then(|| crate::names::map_heading(line)).flatten();
            out.push_str(&link_line(heading.as_deref().unwrap_or(line)));
        }
        out.push('\n');
        // Tags sit directly under the title, as small inline code.
        if !tags_placed && line.starts_with("# ") {
            let rendered: Vec<String> =
                tags.split(',').map(|t| format!("`{}`", t.trim())).collect();
            out.push_str(&format!("\n{}\n", rendered.join(" ")));
            tags_placed = true;
        }
        // The picture of a section, under its heading. A `## ` line inside
        // a code block is code, and a heading met twice gets one picture.
        if !in_fence
            && let Some(heading) = line.strip_prefix("## ")
            && let Some(index) = figures.iter().position(|f| *f == heading.trim())
            && !placed.contains(&index)
        {
            out.push_str(&format!(
                "\n```{FIGURE_BLOCK}\n{}\n```\n",
                block_text(nonce, index)
            ));
            placed.push(index);
        }
    }
    out
}

/// Replace wikilinks in one line of prose.
fn link_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    let mut in_code = false;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('`') {
            in_code = !in_code;
            out.push('`');
            rest = after;
            continue;
        }
        if !in_code
            && let Some(after) = rest.strip_prefix("[[")
            && let Some(end) = after.find("]]")
        {
            let inner = &after[..end];
            let (target, label) = match inner.split_once('|') {
                Some((target, alias)) => (
                    target,
                    crate::names::link_alias(target.trim(), alias.trim()),
                ),
                None => {
                    // A bare link to an overview or the wiki map shows the
                    // name the sidebar and the tab give that note.
                    let stem = inner.split('#').next().unwrap_or("").trim();
                    let stem = stem.rsplit('/').next().unwrap_or(stem);
                    let named = crate::note_label(stem);
                    (inner, (if named == stem { inner } else { named }).into())
                }
            };
            let target = target.split('#').next().unwrap_or("").trim();
            let label = label.trim().trim_end_matches('/');
            out.push_str(&format!("[{label}]({NOTE_SCHEME}{})", encode(target)));
            rest = &after[end + 2..];
            continue;
        }
        let ch = rest.chars().next().expect("rest is not empty");
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_stands_under_the_heading_of_its_section() {
        let note = "---\ntags: [core, module]\n---\n\n# Autostart Module\n\n> Starting the app at sign-in.\n\n## What it does\n\nText.\n\n## Source\n\n- `a.rs`\n\n## How it works\n\nSteps.\n";
        let out = prepare_note_with(note, &["How it works", "What it does"], "n0", |_| {
            Diagram::Source
        });
        assert_eq!(
            out,
            "\n# Autostart Module\n\n`core` `module`\n\n> Starting the app at sign-in.\n\n## What it does\n\n```codelore-figure\nn0:1\n```\n\nText.\n\n## Source\n\n- `a.rs`\n\n## How it works\n\n```codelore-figure\nn0:0\n```\n\nSteps.\n"
        );
        // The block names its picture by number, and carries the nonce.
        assert_eq!(
            app_block(FIGURE_BLOCK, Some(FIGURE_BLOCK), "n0:1\n", "n0"),
            Some(1)
        );
        assert_eq!(
            app_block(FIGURE_BLOCK, Some(FIGURE_BLOCK), " n0:0 ", "n0"),
            Some(0)
        );
        assert_eq!(app_block(FIGURE_BLOCK, Some(FIGURE_BLOCK), "1", "n0"), None);
        assert_eq!(
            app_block(FIGURE_BLOCK, Some(FIGURE_BLOCK), "n1:1", "n0"),
            None
        );
        assert_eq!(
            app_block(FIGURE_BLOCK, Some(DIAGRAM_BLOCK), "n0:1", "n0"),
            None
        );
        assert_eq!(app_block(FIGURE_BLOCK, None, "n0:1", "n0"), None);

        // No picture, no block; a picture of a section the note lacks has
        // no place.
        assert!(!prepare_note(note).contains(FIGURE_BLOCK));
        let none = prepare_note_with(note, &["Gotchas"], "n0", |_| Diagram::Source);
        assert_eq!(none, prepare_note(note));
        // A heading in a code block is code, and a heading met twice gets
        // the picture once.
        let tricky = "# T\n\n```md\n## Gotchas\n```\n\n## Gotchas\n\nA.\n\n## Gotchas\n\nB.\n";
        let out = prepare_note_with(tricky, &["Gotchas"], "n0", |_| Diagram::Source);
        assert_eq!(out.matches(FIGURE_BLOCK).count(), 1);
        assert!(out.contains(
            "```md\n## Gotchas\n```\n\n## Gotchas\n\n```codelore-figure\nn0:0\n```\n\nA.\n"
        ));
    }

    /// The fenced blocks of `text`, anywhere in the document, that are the
    /// app's own fences of either kind for `nonce`: the diagram numbers and
    /// the figure numbers they stand for.
    fn app_fences(text: &str, nonce: &str) -> Vec<(&'static str, usize)> {
        use markdown::{ParseOptions, mdast::Node, to_mdast};
        fn walk(node: &Node, nonce: &str, found: &mut Vec<(&'static str, usize)>) {
            if let Node::Code(code) = node {
                for kind in [DIAGRAM_BLOCK, FIGURE_BLOCK] {
                    if let Some(index) = app_block(kind, code.lang.as_deref(), &code.value, nonce) {
                        found.push((kind, index));
                    }
                }
            }
            for child in node.children().into_iter().flatten() {
                walk(child, nonce, found);
            }
        }
        // The options of the text view (`parse_options` of its Markdown
        // extensions, in vendor/gpui-base): GFM, with math.
        let mut options = ParseOptions::gfm();
        options.constructs.frontmatter = true;
        options.constructs.math_text = true;
        options.constructs.math_flow = true;
        let root = to_mdast(text, &options).unwrap();
        let mut found = Vec::new();
        walk(&root, nonce, &mut found);
        found
    }

    #[test]
    fn a_note_cannot_write_the_apps_own_fences() {
        let nonce = nonce();
        for kind in [DIAGRAM_BLOCK, FIGURE_BLOCK] {
            let hyphen = kind.replace('-', "&#45;");
            let escaped = kind.replace('-', "\\-");
            let forms = [
                format!("```{kind}\n0\n```"),
                format!("~~~{kind}\n0\n~~~"),
                format!("```{hyphen}\n0\n```"),
                format!("```{escaped}\n0\n```"),
                format!("```{kind} and some text\n0\n```"),
                format!("- item\n\n  ```{kind}\n  0\n  ```"),
                format!("> ```{kind}\n> 0\n> ```"),
                format!("```{kind}\n{nonce}:0x\n```"),
            ];
            for form in forms {
                let note = format!("# T\n\n{form}\n");
                // Written by a note, a fence is the note's code.
                let out = prepare_note_with(&note, &[], &nonce, |_| Diagram::Image(0));
                assert!(app_fences(&out, &nonce).is_empty(), "{form}");
            }
        }
        // The fences the app writes are found.
        let note = "# T\n\n```mermaid\nflowchart LR\n    A --> B\n```\n\n## S\n\ntext\n";
        let out = prepare_note_with(note, &["S"], &nonce, |_| Diagram::Image(3));
        assert_eq!(
            app_fences(&out, &nonce),
            [(DIAGRAM_BLOCK, 3), (FIGURE_BLOCK, 0)]
        );
        // And for another page's nonce they are plain code.
        assert!(app_fences(&out, "nother").is_empty());
    }

    #[test]
    fn a_page_prepared_again_is_read_with_the_nonce_of_the_page() {
        // The text view keeps the parser it was given with the page's first
        // nonce, so every later text of the page must carry that one.
        let page = nonce();
        let note = "# T\n\n```mermaid\nflowchart LR\n    A --> B\n```\n";
        let first = prepare_note_with(note, &[], &page, |_| Diagram::Drawing);
        let second = prepare_note_with(note, &[], &page, |_| Diagram::Image(0));
        assert!(app_fences(&first, &page).is_empty());
        assert_eq!(app_fences(&second, &page), [(DIAGRAM_BLOCK, 0)]);
        // A text made with another nonce is not read by the page's parser.
        let other = prepare_note_with(note, &[], &nonce(), |_| Diagram::Image(0));
        assert!(app_fences(&other, &page).is_empty());
        assert_ne!(nonce(), nonce());
    }

    #[test]
    fn the_names_of_the_apps_fences_in_a_notes_text_stay_as_written() {
        let note = "# T\n\nThe fence codelore-diagram and codelore-figure in a paragraph.\n\n```md\n```codelore-figure\ncodelore-diagram\n~~~\n```\n";
        let out = prepare_note_with(note, &[], "n0", |_| Diagram::Image(0));
        assert_eq!(out, note);
    }

    #[test]
    fn converts_wikilinks_outside_code() {
        let note = "---\ntags: [core, demo]\n---\n\n# Title\n\n> Summary with [[Other Note]].\n\nSee [[01-Core/demo/_index|demo/]] and `[[not a link]]`.\n\n```mermaid\nA[[stays]] --> B\n```\n";
        let out = prepare_note(note);
        assert!(!out.contains("tags: ["));
        assert!(out.contains("# Title\n\n`core` `demo`\n"));
        assert!(out.contains("[Other Note](codelore://note/Other%20Note)"));
        assert!(out.contains("[demo](codelore://note/01-Core%2Fdemo%2F_index)"));
        assert!(out.contains("`[[not a link]]`"));
        assert!(out.contains("A[[stays]] --> B"));
    }

    #[test]
    fn a_map_speaks_the_words_of_the_sidebar_and_a_note_keeps_its_own() {
        let map = "---\ntags: [moc, core]\n---\n\n# Core — Map of Content\n\n## 🧩 Patterns\n\n- [[01-Core/_index|Core]]\n";
        let out = prepare_note(map);
        assert!(out.contains("# Code\n"), "{out}");
        assert!(!out.contains("`moc`"), "{out}");
        assert!(out.contains("## 🧩 How To Add One More\n"), "{out}");
        assert!(
            out.contains("[Code](codelore://note/01-Core%2F_index)"),
            "{out}"
        );
        let note = prepare_note("---\ntags: [core]\n---\n\n# X\n\n## 🧩 Patterns\n");
        assert!(note.contains("## 🧩 Patterns\n"), "{note}");
    }

    #[test]
    fn a_link_to_an_overview_or_the_wiki_map_shows_the_name_the_app_gives_it() {
        let out = link_line(
            "[[_index]], [[01-Core/_index#Notes]], [[_HOME]], [[a/_index|Zone]], [[Foo#_index]]",
        );
        assert_eq!(
            out,
            "[Overview](codelore://note/_index), [Overview](codelore://note/01-Core%2F_index), \
             [Wiki map](codelore://note/_HOME), [Zone](codelore://note/a%2F_index), \
             [Foo#_index](codelore://note/Foo)"
        );
    }

    #[test]
    fn replaces_renderable_diagrams_and_keeps_the_rest() {
        let note = "# T\n\n```mermaid\nflowchart LR\n    A --> B\n```\n\ntext\n\n```mermaid\nbroken\n```\n\n```rust\nlet x = 1;\n```\n";
        let mut seen = Vec::new();
        let out = prepare_note_with(note, &[], "n0", |source| {
            seen.push(source.to_string());
            if source.starts_with("flowchart") {
                Diagram::Image(0)
            } else {
                Diagram::Source
            }
        });
        assert_eq!(seen, ["flowchart LR\n    A --> B\n", "broken\n"]);
        assert!(out.contains("```codelore-diagram\nn0:0\n```\n"));
        assert!(!out.contains("flowchart LR"));
        assert!(out.contains("```mermaid\nbroken\n```"));
        assert!(out.contains("```rust\nlet x = 1;\n```"));
    }

    #[test]
    fn a_diagram_being_drawn_leaves_a_line_in_its_place() {
        let note =
            "# T\n\nbefore\n\n```mermaid\nflowchart LR\n    A --> B\n```\n\nafter [[Other]]\n";
        let out = prepare_note_with(note, &[], "n0", |_| Diagram::Drawing);
        assert!(out.contains(&format!("before\n\n{DRAWING}\n\nafter ")));
        assert!(!out.contains("flowchart LR"));
        assert!(!out.contains("```"));
        assert!(out.contains("[Other](codelore://note/Other)"));
    }

    #[test]
    fn link_targets_round_trip() {
        for name in ["Scan Module", "01-Core/x/_index", "Ünï ✓", "a%b"] {
            assert_eq!(decode(&encode(name)), name);
        }
    }
}
