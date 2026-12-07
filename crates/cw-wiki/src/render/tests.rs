//! The test facts of the notes: the notes of test suites, and what tests
//! reach the code of a module or type note.

use std::collections::{HashMap, HashSet};

use cw_vault::lint::is_line_ref;

use super::{Doc, RenderCtx, unit_noun};
use crate::plan::{Plan, Planned, Repo, Subject};
use crate::suites::{Place, Suite};
use crate::testmap::{NearTests, TestFile};
use crate::words::count;

/// Test names a suite note lists for one file before it counts the rest.
const MAX_TEST_NAMES: usize = 40;
/// Code notes a suite note links before it counts the rest.
const MAX_PROTECTED: usize = 20;

/// What tests reach the code of a note.
pub(super) enum Tested {
    /// A module or type note: the tests nearest to its files.
    Code { near: NearTests },
}

/// The tests that reach each module and type note of `plan`, by note id.
pub(super) fn tested(repo: &Repo, plan: &Plan) -> HashMap<String, Tested> {
    let mut out = HashMap::new();
    for note in &plan.notes {
        if let Subject::Module(_) | Subject::Type(_) = &note.subject {
            let near = repo.tests.nearest(&note.sources);
            out.insert(note.id.clone(), Tested::Code { near });
        }
    }
    out
}

/// `text` in a code span, or `None` when a span cannot hold it as it is: it
/// is empty, holds a backtick or a line end, or would read as a file with a
/// line number.
fn code(text: &str) -> Option<String> {
    (!text.is_empty() && !text.contains(['`', '\n', '\r']) && !is_line_ref(text))
        .then(|| format!("`{text}`"))
}

impl RenderCtx<'_> {
    fn suite(&self, id: &str) -> Option<&Suite> {
        self.plan.suites.iter().find(|s| s.id == id)
    }

    fn test_file(&self, path: &str) -> Option<&TestFile> {
        let files = &self.repo.tests.test_files;
        let at = files.binary_search_by(|t| t.path.as_str().cmp(path)).ok()?;
        Some(&files[at])
    }

    /// The summary of a suite note: whose tests, where, how many.
    pub(super) fn suite_summary(&self, id: &str) -> String {
        let Some(suite) = self.suite(id) else {
            return String::new();
        };
        let unit = &self.repo.units.list[suite.unit];
        let whose = format!("the `{}` {}", unit.package, unit_noun(unit.language));
        match &suite.place {
            Place::Folder(folder) => format!(
                "Tests of {whose} in `{folder}`: {}, {}.",
                count(suite.files.len(), "file"),
                count(suite.tests, "test")
            ),
            Place::File(path) => format!(
                "Tests of {whose} in `{path}`: {}.",
                count(suite.tests, "test")
            ),
            Place::Loose(_) => format!(
                "Tests beside the code of {whose}: {}, {}.",
                count(suite.files.len(), "file"),
                count(suite.tests, "test")
            ),
        }
    }

    pub(super) fn render_suite(&self, doc: &mut Doc, note: &Planned, id: &str) {
        let Some(suite) = self.suite(id) else {
            return;
        };
        doc.section(
            "Source",
            note.sources
                .iter()
                .map(|path| format!("- `{path}` — test file"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let entries: Vec<String> = suite
            .files
            .iter()
            .filter_map(|path| self.test_file(path))
            .map(|file| {
                let mut entry = format!("- `{}` — {}", file.path, count(file.tests.len(), "test"));
                let names: Vec<String> = file
                    .tests
                    .iter()
                    .filter_map(|t| code(&t.name))
                    .take(MAX_TEST_NAMES)
                    .collect();
                if !names.is_empty() {
                    entry.push_str(&format!(": {}", names.join(", ")));
                    let more = file.tests.len() - names.len();
                    if more > 0 {
                        entry.push_str(&format!(" and {more} more"));
                    }
                }
                entry.push('.');
                if let Some(command) = code(&file.command) {
                    entry.push_str(&format!(" Run: {command}."));
                }
                entry
            })
            .collect();
        doc.section("Tests", entries.join("\n"));
        doc.section("Protects", self.protects(suite));
        let unit = &self.repo.units.list[suite.unit];
        doc.section(
            "See also",
            self.see_also(&[self.link(&format!("crate:{}", unit.name))]),
        );
    }

    /// Links to the code notes whose `Tested by` lists a file of `suite`, by
    /// title.
    fn protects(&self, suite: &Suite) -> String {
        let files: HashSet<&str> = suite.files.iter().map(String::as_str).collect();
        let mut notes: Vec<(String, String)> = self
            .tested
            .iter()
            .filter(|(_, tested)| match tested {
                Tested::Code { near } => near.files.iter().any(|f| files.contains(f.as_str())),
            })
            .filter_map(|(id, _)| Some((self.name(id), self.link(id)?)))
            .collect();
        notes.sort_by(|a, b| {
            a.0.to_lowercase()
                .cmp(&b.0.to_lowercase())
                .then(a.0.cmp(&b.0))
        });
        let more = notes.len().saturating_sub(MAX_PROTECTED);
        let mut lines: Vec<String> = notes
            .into_iter()
            .take(MAX_PROTECTED)
            .map(|(_, link)| format!("- {link}"))
            .collect();
        if more > 0 {
            lines.push(format!("- and {more} more"));
        }
        lines.join("\n")
    }
}
