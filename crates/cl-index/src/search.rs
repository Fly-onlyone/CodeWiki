//! Full-text search over notes, symbols and files (SQLite FTS5, BM25).

use cl_core::Result;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::store::{Index, db};

/// One searchable unit. `kind` is `note`, `symbol` or `file`; `key` is the
/// note path, qualified symbol name or file path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    pub kind: String,
    pub key: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hit {
    pub kind: String,
    pub key: String,
    pub title: String,
    pub snippet: String,
    /// Higher is better.
    pub score: f64,
}

/// Words that carry no meaning of their own. With the OR in `fts_query`, a
/// query like "Tests of" would list every note that merely holds "of".
const STOP_WORDS: [&str; 19] = [
    "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "in", "is", "it", "of", "on",
    "or", "the", "to", "with",
];

/// The words of a query without the stop words; a query made only of stop
/// words keeps them all, so a search for "of" still finds something.
fn query_words(text: &str) -> Vec<String> {
    let all = words(text);
    let kept: Vec<String> = all
        .iter()
        .filter(|w| !STOP_WORDS.contains(&w.as_str()))
        .cloned()
        .collect();
    if kept.is_empty() { all } else { kept }
}

/// Turn free text into an FTS5 query: each word becomes a quoted prefix term,
/// joined with OR so partial matches still rank. Quoting keeps user input from
/// being read as FTS5 syntax.
fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<String> = query_words(text)
        .iter()
        .map(|t| format!("\"{t}\"*"))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" OR "))
}

/// The words of a text as the full-text index reads them, in lower case.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// A title or query compared without case, surrounding blanks and a trailing
/// `.md`.
fn normalized(text: &str) -> String {
    let lower = text.trim().to_lowercase();
    lower
        .strip_suffix(".md")
        .unwrap_or(&lower)
        .trim()
        .to_string()
}

/// Bonus added to the score of a hit per rank step above the plain text match.
const TIER_BONUS: f64 = 1000.0;

/// How many titles of the query's length one search reads to find the exact
/// one; a handful of notes at most share a title.
const EXACT_TITLES: usize = 20;

#[cfg(test)]
thread_local! {
    /// Rows the queries of a search handed over, for the tests.
    static ROWS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The tiers below this one (0 and 1) answer a query by name; a merge with
/// other matches keeps them on top.
pub const PINNED_TIERS: u8 = 2;

/// The query as the tiers read it.
struct Probe<'a> {
    /// Lower case, trimmed, without a trailing `.md`.
    wanted: &'a str,
    /// Lower case and trimmed, as typed.
    typed: &'a str,
    words: &'a [String],
}

impl Probe<'_> {
    /// How well a hit's title answers the query: 0 for a note titled like
    /// the query, 1 for a symbol or file whose name or path equals it, 2 for a
    /// note whose title starts with it or holds every word of it, 3 for the
    /// rest.
    fn tier(&self, hit: &Hit) -> u8 {
        let title = normalized(&hit.title);
        if hit.kind == "note" {
            if title == self.wanted {
                return 0;
            }
            let title_words = words(&title);
            let holds_every_word = self
                .words
                .iter()
                .all(|w| title_words.iter().any(|t| t.starts_with(w.as_str())));
            if title.starts_with(self.wanted) || holds_every_word {
                return 2;
            }
            return 3;
        }
        let key = hit.key.to_lowercase();
        if title == self.wanted || key == self.wanted || key == self.typed {
            1
        } else {
            3
        }
    }
}

impl Index {
    /// Replace all documents of the given kinds.
    pub fn replace_documents(&mut self, kinds: &[&str], docs: &[Document]) -> Result<()> {
        let err = db("writing search documents");
        let tx = self.conn.transaction().map_err(&err)?;
        for kind in kinds {
            tx.execute("DELETE FROM documents WHERE kind = ?1", [kind])
                .map_err(&err)?;
        }
        {
            let mut stmt = tx
                .prepare("INSERT INTO documents (kind, key, title, body) VALUES (?1, ?2, ?3, ?4)")
                .map_err(&err)?;
            for d in docs {
                stmt.execute(params![d.kind, d.key, d.title, d.body])
                    .map_err(&err)?;
            }
        }
        tx.commit().map_err(&err)
    }

    /// Replace the one document of `kind` and `key`; `None` only removes it.
    pub fn replace_document(
        &mut self,
        kind: &str,
        key: &str,
        document: Option<&Document>,
    ) -> Result<()> {
        let err = db("writing a search document");
        let tx = self.conn.transaction().map_err(&err)?;
        tx.execute(
            "DELETE FROM documents WHERE kind = ?1 AND key = ?2",
            params![kind, key],
        )
        .map_err(&err)?;
        if let Some(d) = document {
            tx.execute(
                "INSERT INTO documents (kind, key, title, body) VALUES (?1, ?2, ?3, ?4)",
                params![d.kind, d.key, d.title, d.body],
            )
            .map_err(&err)?;
        }
        tx.commit().map_err(&err)
    }

    /// Every stored document of the given kinds, in the order they were
    /// written. Embedding them again needs no scan of the repository.
    pub fn documents(&self, kinds: &[&str]) -> Result<Vec<Document>> {
        let err = db("reading search documents");
        let mut stmt = self
            .conn
            .prepare("SELECT kind, key, title, body FROM documents ORDER BY rowid")
            .map_err(&err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Document {
                    kind: r.get(0)?,
                    key: r.get(1)?,
                    title: r.get(2)?,
                    body: r.get(3)?,
                })
            })
            .map_err(&err)?;
        let mut out = Vec::new();
        for row in rows {
            let document = row.map_err(&err)?;
            if kinds.contains(&document.kind.as_str()) {
                out.push(document);
            }
        }
        Ok(out)
    }

    /// Search documents. `kind` restricts results when given. Title matches
    /// weigh five times body matches. A note titled like the text comes first,
    /// then a symbol or file named or placed exactly like it, then notes whose
    /// title starts with the text or holds all its words, then the rest by
    /// score. The other callers (the server, the bridge) order their results
    /// from this one.
    pub fn search(&self, text: &str, kind: Option<&str>, limit: usize) -> Result<Vec<Hit>> {
        Ok(self
            .search_tiered(text, kind, limit)?
            .into_iter()
            .map(|(_, hit)| hit)
            .collect())
    }

    /// [`Index::search`] with the tier of each hit (see [`PINNED_TIERS`]).
    /// The hits of tier 0 and 1 answer the query by name; a caller that merges
    /// other matches in keeps them above the merged list.
    pub fn search_tiered(
        &self,
        text: &str,
        kind: Option<&str>,
        limit: usize,
    ) -> Result<Vec<(u8, Hit)>> {
        let Some(query) = fts_query(text) else {
            return Ok(Vec::new());
        };
        let query_words = query_words(text);
        let wanted = normalized(text);
        let typed = text.trim().to_lowercase();
        let in_title = format!(
            "title : ({})",
            query_words
                .iter()
                .map(|w| format!("\"{w}\"*"))
                .collect::<Vec<_>>()
                .join(" AND ")
        );
        let probe = Probe {
            wanted: &wanted,
            typed: &typed,
            words: &query_words,
        };
        // Each query below reads at most its LIMIT rows: `limit` for the words
        // anywhere, `limit` for the words in the title, EXACT_TITLES for the
        // titles as long as the text.
        let length = wanted.chars().count() as i64;
        let mut hits = self.matches(&query, kind, limit, &probe, None)?;
        let by_title = self.matches(&in_title, kind, limit, &probe, None)?;
        let exact = self.matches(
            &in_title,
            kind,
            EXACT_TITLES,
            &probe,
            Some((length, length + 3)),
        )?;
        for hit in by_title.into_iter().chain(exact) {
            if !hits.iter().any(|h| h.kind == hit.kind && h.key == hit.key) {
                hits.push(hit);
            }
        }
        let mut ranked: Vec<(u8, Hit)> = hits
            .into_iter()
            .map(|hit| (probe.tier(&hit), hit))
            .collect();
        for (rank, hit) in &mut ranked {
            hit.score += f64::from(3 - *rank) * TIER_BONUS;
        }
        ranked.sort_by(|(_, a), (_, b)| b.score.total_cmp(&a.score).then(a.key.cmp(&b.key)));
        ranked.truncate(limit);
        Ok(ranked)
    }

    /// The best `limit` documents for one full-text query, those titled or
    /// named exactly like the text first. `lengths` keeps the titles as long
    /// as the text, or that long with a trailing `.md`, so that a title with letters SQLite
    /// does not fold is still read when other titles match the words as well;
    /// the caller decides in Rust which of them are exact.
    fn matches(
        &self,
        query: &str,
        kind: Option<&str>,
        limit: usize,
        probe: &Probe,
        lengths: Option<(i64, i64)>,
    ) -> Result<Vec<Hit>> {
        let err = db("searching");
        let mut stmt = self
            .conn
            .prepare(
                "SELECT kind, key, title, \
                        snippet(documents, 3, '', '', ' … ', 24), \
                        -bm25(documents, 0.0, 0.0, 5.0, 1.0) AS score \
                 FROM documents \
                 WHERE documents MATCH ?1 AND (?2 IS NULL OR kind = ?2) \
                   AND (?6 IS NULL OR length(trim(title)) = ?6 \
                        OR (length(trim(title)) = ?7 AND lower(trim(title)) LIKE '%.md')) \
                 ORDER BY (lower(trim(title)) IN (?4, ?4 || '.md') OR lower(key) = ?5) DESC, \
                          score DESC, key \
                 LIMIT ?3",
            )
            .map_err(&err)?;
        let rows = stmt
            .query_map(
                params![
                    query,
                    kind,
                    limit as i64,
                    probe.wanted,
                    probe.typed,
                    lengths.map(|l| l.0),
                    lengths.map(|l| l.1)
                ],
                |r| {
                    #[cfg(test)]
                    ROWS_READ.with(|n| n.set(n.get() + 1));
                    Ok(Hit {
                        kind: r.get(0)?,
                        key: r.get(1)?,
                        title: r.get(2)?,
                        snippet: r.get(3)?,
                        score: r.get(4)?,
                    })
                },
            )
            .map_err(&err)?;
        rows.collect::<rusqlite::Result<Vec<Hit>>>().map_err(&err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(kind: &str, key: &str, title: &str, body: &str) -> Document {
        Document {
            kind: kind.into(),
            key: key.into(),
            title: title.into(),
            body: body.into(),
        }
    }

    fn index() -> Index {
        let mut index = Index::open_in_memory().unwrap();
        index
            .replace_documents(
                &["note", "symbol"],
                &[
                    doc(
                        "note",
                        "01-Core/Hashing.md",
                        "Hashing",
                        "Content hashing detects edited notes.",
                    ),
                    doc(
                        "note",
                        "01-Core/Vault.md",
                        "Vault",
                        "The vault stores notes. Hashing is mentioned once.",
                    ),
                    doc(
                        "symbol",
                        "cl_core::hash::sha256_hex",
                        "sha256_hex",
                        "Lowercase hex SHA-256 of bytes.",
                    ),
                ],
            )
            .unwrap();
        index
    }

    #[test]
    fn ranks_title_matches_first() {
        let hits = index().search("hashing", None, 10).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].key, "01-Core/Hashing.md");
        assert!(hits[0].score > hits[1].score);
    }

    #[test]
    fn filters_by_kind_and_matches_prefixes_and_underscores() {
        let index = index();
        let hits = index.search("sha256", Some("symbol"), 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].key, "cl_core::hash::sha256_hex");
        assert_eq!(index.search("sha256_hex", None, 10).unwrap().len(), 1);
        assert!(index.search("sha256", Some("note"), 10).unwrap().is_empty());
    }

    #[test]
    fn hostile_input_is_not_parsed_as_syntax() {
        let index = index();
        assert!(index.search("\"", None, 10).unwrap().is_empty());
        assert!(index.search("", None, 10).unwrap().is_empty());
        assert_eq!(
            index.search("vault AND (", None, 10).unwrap()[0].key,
            "01-Core/Vault.md"
        );
    }

    fn ci_index() -> Index {
        let mut index = Index::open_in_memory().unwrap();
        let long = "Runs cargo fmt and clippy on every push. ".repeat(40);
        index
            .replace_documents(
                &["note", "symbol", "file"],
                &[
                    doc(
                        "file",
                        ".github/workflows/ci.yml",
                        "ci.yml",
                        "github workflows ci yml",
                    ),
                    doc(
                        "symbol",
                        "tests::TITLE",
                        "TITLE",
                        "tests::TITLE\nconst TITLE: &str\nCI Workflow (ci.yml)",
                    ),
                    doc(
                        "symbol",
                        "ci::run",
                        "run",
                        "ci::run\nfn run()\nRuns the CI workflow",
                    ),
                    doc(
                        "note",
                        "05-Operations/_index.md",
                        "Operations",
                        "CI Workflow (ci.yml), CI Workflow (docker.yml) and more.",
                    ),
                    doc(
                        "note",
                        "05-Operations/CI Workflow (security.yml).md",
                        "CI Workflow (security.yml)",
                        &long,
                    ),
                    doc(
                        "note",
                        "05-Operations/CI Workflow (docker.yml).md",
                        "CI Workflow (docker.yml)",
                        &long,
                    ),
                    doc(
                        "note",
                        "05-Operations/CI Workflow (ci.yml).md",
                        "CI Workflow (ci.yml)",
                        &long,
                    ),
                    doc(
                        "note",
                        "05-Operations/From Push to Release.md",
                        "From Push to Release",
                        "The CI Workflow (ci.yml) runs first, then the release workflow.",
                    ),
                ],
            )
            .unwrap();
        index
    }

    #[test]
    fn a_note_titled_like_the_query_comes_first() {
        let index = ci_index();
        let note = "05-Operations/CI Workflow (ci.yml).md";
        for query in [
            "CI Workflow (ci.yml)",
            "  ci workflow (CI.YML) ",
            "CI Workflow (ci.yml).md",
        ] {
            let hits = index.search(query, None, 10).unwrap();
            assert_eq!(hits[0].key, note, "query {query:?}");
        }
        assert_eq!(
            index.search("CI Workflow (ci.yml)", None, 1).unwrap().len(),
            1
        );
    }

    #[test]
    fn notes_whose_titles_hold_the_words_come_before_text_only_matches() {
        let hits = ci_index().search("ci workflow", None, 10).unwrap();
        let notes: Vec<&str> = hits.iter().take(3).map(|h| h.kind.as_str()).collect();
        assert_eq!(notes, ["note", "note", "note"]);
        let keys: Vec<&str> = hits.iter().take(3).map(|h| h.key.as_str()).collect();
        for title_note in [
            "05-Operations/CI Workflow (ci.yml).md",
            "05-Operations/CI Workflow (docker.yml).md",
            "05-Operations/CI Workflow (security.yml).md",
        ] {
            assert!(keys.contains(&title_note), "{title_note} in {keys:?}");
        }
        let words = ci_index().search("workflow security", None, 10).unwrap();
        assert_eq!(words[0].key, "05-Operations/CI Workflow (security.yml).md");
    }

    #[test]
    fn a_stop_word_alone_does_not_make_a_hit() {
        let mut index = Index::open_in_memory().unwrap();
        index
            .replace_documents(
                &["note"],
                &[
                    doc("note", "Testing.md", "Testing", "How tests run."),
                    doc("note", "Kind.md", "Kind", "The kind of a symbol."),
                ],
            )
            .unwrap();
        let keys: Vec<String> = index
            .search("Tests of", None, 10)
            .unwrap()
            .into_iter()
            .map(|h| h.key)
            .collect();
        assert!(keys.contains(&"Testing.md".to_string()), "{keys:?}");
        assert!(!keys.contains(&"Kind.md".to_string()), "{keys:?}");
        let only_stop_word = index.search("of", None, 10).unwrap();
        assert!(only_stop_word.iter().any(|h| h.key == "Kind.md"));
    }

    #[test]
    fn an_exact_symbol_name_or_file_path_keeps_its_place() {
        let index = ci_index();
        let hits = index.search("TITLE", None, 10).unwrap();
        assert_eq!(hits[0].key, "tests::TITLE");
        let hits = index.search(".github/workflows/ci.yml", None, 10).unwrap();
        assert_eq!(hits[0].key, ".github/workflows/ci.yml");
        let hits = index.search("ci::run", None, 10).unwrap();
        assert_eq!(hits[0].key, "ci::run");
    }

    #[test]
    fn a_file_path_typed_with_its_extension_is_an_exact_match() {
        let mut index = Index::open_in_memory().unwrap();
        index
            .replace_documents(
                &["file", "note"],
                &[
                    doc("file", "docs/guide.md", "guide.md", "docs guide md"),
                    doc(
                        "note",
                        "Guide Notes.md",
                        "Docs Guide Notes",
                        "docs/guide.md docs guide md",
                    ),
                ],
            )
            .unwrap();
        let hits = index.search_tiered("Docs/Guide.md", None, 10).unwrap();
        assert_eq!((hits[0].0, hits[0].1.key.as_str()), (1, "docs/guide.md"));
    }

    #[test]
    fn a_title_with_non_ascii_letters_is_found_among_many_title_matches() {
        let mut index = Index::open_in_memory().unwrap();
        let mut docs: Vec<Document> = (0..30)
            .map(|n| {
                doc(
                    "note",
                    &format!("a{n:02}.md"),
                    &format!("Über Weg {n}"),
                    "über weg ".repeat(5).as_str(),
                )
            })
            .collect();
        docs.push(doc("note", "z.md", "Über Weg", &"x ".repeat(500)));
        index.replace_documents(&["note"], &docs).unwrap();
        let hits = index.search_tiered("über weg", None, 5).unwrap();
        assert_eq!((hits[0].0, hits[0].1.key.as_str()), (0, "z.md"));
    }

    #[test]
    fn a_one_letter_query_reads_no_more_rows_than_the_limits_allow() {
        let mut index = Index::open_in_memory().unwrap();
        let docs: Vec<Document> = (0..500)
            .map(|n| doc("note", &format!("n{n}.md"), &format!("Weg {n}"), "weg weg"))
            .collect();
        index.replace_documents(&["note"], &docs).unwrap();
        for query in ["w", "W", "we"] {
            ROWS_READ.with(|n| n.set(0));
            let hits = index.search(query, None, 5).unwrap();
            assert_eq!(hits.len(), 5);
            let read = ROWS_READ.with(|n| n.get());
            assert!(read <= 5 + 5 + EXACT_TITLES, "{query:?} read {read} rows");
        }
    }

    #[test]
    fn empty_and_punctuation_only_queries_find_nothing() {
        let index = ci_index();
        for query in ["", "   ", "()", ". ( ) .", "\"\""] {
            assert!(index.search(query, None, 10).unwrap().is_empty());
        }
    }

    #[test]
    fn gives_back_the_documents_of_the_kinds_asked_for() {
        let index = index();
        let notes = index.documents(&["note"]).unwrap();
        assert_eq!(
            notes,
            [
                doc(
                    "note",
                    "01-Core/Hashing.md",
                    "Hashing",
                    "Content hashing detects edited notes.",
                ),
                doc(
                    "note",
                    "01-Core/Vault.md",
                    "Vault",
                    "The vault stores notes. Hashing is mentioned once.",
                ),
            ]
        );
        assert_eq!(index.documents(&["note", "symbol"]).unwrap().len(), 3);
        assert!(index.documents(&["file"]).unwrap().is_empty());
    }

    #[test]
    fn replacing_one_kind_keeps_the_others() {
        let mut index = index();
        index.replace_documents(&["note"], &[]).unwrap();
        assert!(index.search("hashing", None, 10).unwrap().is_empty());
        assert_eq!(index.search("sha256", None, 10).unwrap().len(), 1);
    }
}
