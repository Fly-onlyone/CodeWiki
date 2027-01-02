//! What each feature of the software holds: a copy of what the vault says,
//! for the queries that go from a note to its feature.

use cl_core::Result;
use rusqlite::{OptionalExtension, params};

use crate::Index;
use crate::store::db;

/// One note of a feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureNote {
    /// Vault path of the note.
    pub note: String,
    pub feature: String,
    /// The part of the feature it is in, if any.
    pub part: Option<String>,
}

/// The features of a repository and their notes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeatureFacts {
    /// The name and the sentence of each, in the order of the list.
    pub features: Vec<(String, String)>,
    pub notes: Vec<FeatureNote>,
    /// Vault paths of the notes about the code that no feature holds.
    pub not_placed: Vec<String>,
}

/// A feature as the overview of a repository names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureRow {
    pub name: String,
    pub says: String,
    pub notes: usize,
}

impl Index {
    /// Replace the features and their notes in one transaction.
    pub fn replace_features(&mut self, facts: &FeatureFacts) -> Result<()> {
        let err = db("writing the features");
        let tx = self.conn.transaction().map_err(&err)?;
        tx.execute_batch("DELETE FROM features; DELETE FROM feature_notes;")
            .map_err(&err)?;
        {
            let mut stmt = tx
                .prepare("INSERT INTO features VALUES (?1, ?2, ?3)")
                .map_err(&err)?;
            for (place, (name, says)) in facts.features.iter().enumerate() {
                stmt.execute(params![place as i64, name, says])
                    .map_err(&err)?;
            }
            // A note with no feature is one that is not placed yet.
            let mut stmt = tx
                .prepare("INSERT OR REPLACE INTO feature_notes VALUES (?1, ?2, ?3)")
                .map_err(&err)?;
            for note in &facts.notes {
                stmt.execute(params![note.note, note.feature, note.part])
                    .map_err(&err)?;
            }
            for note in &facts.not_placed {
                stmt.execute(params![note, None::<String>, None::<String>])
                    .map_err(&err)?;
            }
        }
        tx.commit().map_err(&err)
    }

    /// The features in the order of the list, each with how many notes it
    /// holds; empty when the repository has no list.
    pub fn features(&self) -> Result<Vec<FeatureRow>> {
        self.collect(
            "SELECT f.name, f.says, COUNT(n.note) FROM features f \
             LEFT JOIN feature_notes n ON n.feature = f.name \
             GROUP BY f.place ORDER BY f.place",
            [],
            |row| {
                Ok(FeatureRow {
                    name: row.get(0)?,
                    says: row.get(1)?,
                    notes: row.get::<_, i64>(2)? as usize,
                })
            },
        )
    }

    /// The feature that holds the note at the vault path `note`, and the part
    /// of it; `None` for a note that is in none.
    pub fn feature_of(&self, note: &str) -> Result<Option<(String, Option<String>)>> {
        self.conn
            .query_row(
                "SELECT feature, part FROM feature_notes WHERE note = ?1 AND feature IS NOT NULL",
                [note],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(db("reading the feature of a note"))
    }

    /// The notes about the code that no feature holds, by path.
    pub fn notes_without_a_feature(&self) -> Result<Vec<String>> {
        self.collect(
            "SELECT note FROM feature_notes WHERE feature IS NULL ORDER BY note",
            [],
            |row| row.get(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_in_one_feature_and_a_feature_may_run_empty() {
        let mut index = Index::open_in_memory().unwrap();
        assert!(index.features().unwrap().is_empty());
        let note = |note: &str, part: Option<&str>| FeatureNote {
            note: note.into(),
            feature: "Git".into(),
            part: part.map(str::to_string),
        };
        let facts = FeatureFacts {
            features: vec![
                ("Terminal".into(), "A command line.".into()),
                ("Git".into(), "Commits.".into()),
            ],
            notes: vec![note("a.md", Some("The Log")), note("b.md", None)],
            not_placed: vec!["c.md".into()],
        };
        index.replace_features(&facts).unwrap();
        let rows: Vec<(String, usize)> = index
            .features()
            .unwrap()
            .into_iter()
            .map(|row| (row.name, row.notes))
            .collect();
        assert_eq!(rows, [("Terminal".into(), 0), ("Git".to_string(), 2)]);
        assert_eq!(
            index.feature_of("a.md").unwrap(),
            Some(("Git".into(), Some("The Log".into())))
        );
        assert_eq!(index.feature_of("c.md").unwrap(), None);
        assert_eq!(index.notes_without_a_feature().unwrap(), ["c.md"]);
        // Written again, nothing of before is left.
        index.replace_features(&FeatureFacts::default()).unwrap();
        assert!(index.features().unwrap().is_empty());
        assert_eq!(index.feature_of("a.md").unwrap(), None);
    }
}
