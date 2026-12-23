//! The test facts of the notes: the notes of test suites, the `Tested by`
//! section of a module, type or crate note, and the guide to the tests.

use std::collections::{HashMap, HashSet};

use cl_vault::lint::is_line_ref;

use super::{Doc, RenderCtx, unit_noun};
use crate::commands::{self, Label};
use crate::filemap::MAX_FILES_LISTED;
use crate::plan::{Plan, Planned, Repo, Subject};
use crate::rustscan::is_unit_test_file;
use crate::suites::{Place, Suite, unit_of_file};
use crate::testmap::{NearTests, TestFile, TestKind};
use crate::words::{count, join_and, path_span};

/// What `Tested by` says of code no test reaches at all.
const NO_TEST: &str = "No test reaches this code.";
/// What `Tested by` says of code that tests reach only from farther away
/// than [`crate::testmap::NEAR_HOPS`] steps.
const NO_NEAR_TEST: &str = "No test file reaches this code within three steps.";

/// Test names a suite note lists for one file before it counts the rest.
const MAX_TEST_NAMES: usize = 40;
/// Code notes a suite note links before it counts the rest.
const MAX_PROTECTED: usize = 20;
/// Files no test reaches that the guide to the tests lists.
const MAX_UNREACHED: usize = 20;
/// Files of unit tests a code note names before it counts the rest.
const MAX_UNIT_FILES: usize = 8;

/// What tests reach the code of a note.
pub(super) enum Tested {
    /// A module or type note: the tests nearest to its files.
    Code {
        /// The note's files with tests written inside them.
        inline_files: Vec<String>,
        near: NearTests,
    },
    /// A crate note of a unit that has tests of its own. A unit without any
    /// reads like a module note: [`Tested::Code`] over its files.
    Unit {
        /// Ids of the unit's suites.
        suites: Vec<String>,
        /// Tests written inside the unit's source files.
        inline: usize,
        /// Unit tests in files of their own beside them.
        apart: usize,
        /// The commands that run the unit's tests.
        commands: Vec<String>,
    },
}

impl Tested {
    /// Whether the section names a test: inline, a test file or a suite.
    fn names_a_test(&self) -> bool {
        match self {
            Self::Code { near, .. } => {
                near.inline_tests + near.unit_file_tests > 0 || !near.files.is_empty()
            }
            Self::Unit {
                suites,
                inline,
                apart,
                ..
            } => inline + apart > 0 || !suites.is_empty(),
        }
    }
}

/// The tests that reach each module, type and crate note of `plan`, by
/// note id.
pub(super) fn tested(repo: &Repo, plan: &Plan) -> HashMap<String, Tested> {
    let map = &repo.tests;
    let has_inline_tests = |path: &str| {
        map.test_files
            .binary_search_by(|t| t.path.as_str().cmp(path))
            .is_ok_and(|at| !map.test_files[at].tests.is_empty())
    };
    // The files and the unit tests of each unit, inside its source files and
    // beside them, found once for all notes.
    let mut files_of: Vec<Vec<String>> = vec![Vec::new(); repo.units.list.len()];
    for file in &map.files {
        if let Some(unit) = unit_of_file(&repo.units, &file.path) {
            files_of[unit].push(file.path.clone());
        }
    }
    let mut unit_tests_of: Vec<(usize, usize)> = vec![(0, 0); repo.units.list.len()];
    for test in map.test_files.iter().filter(|t| t.kind == TestKind::Unit) {
        if let Some(unit) = unit_of_file(&repo.units, &test.path) {
            let (inline, apart) = &mut unit_tests_of[unit];
            if is_unit_test_file(&test.path) {
                *apart += test.tests.len();
            } else {
                *inline += test.tests.len();
            }
        }
    }
    let mut out = HashMap::new();
    for note in &plan.notes {
        let tested = match &note.subject {
            Subject::Module(_) | Subject::Type(_) => Tested::Code {
                inline_files: note
                    .sources
                    .iter()
                    .filter(|path| has_inline_tests(path))
                    .cloned()
                    .collect(),
                near: map.nearest(&note.sources),
            },
            Subject::Crate(name) => {
                let Some(index) = repo.units.list.iter().position(|u| &u.name == name) else {
                    continue;
                };
                let suites: Vec<String> = plan
                    .suites
                    .iter()
                    .filter(|s| s.unit == index)
                    .map(|s| s.id.clone())
                    .collect();
                let (inline, apart) = unit_tests_of[index];
                if suites.is_empty() && inline + apart == 0 {
                    // No test of its own: it reads like a code note, with the
                    // tests of other units that reach it, or the sentence
                    // that none does.
                    out.insert(
                        note.id.clone(),
                        Tested::Code {
                            inline_files: Vec::new(),
                            near: map.nearest(&files_of[index]),
                        },
                    );
                    continue;
                }
                Tested::Unit {
                    suites,
                    inline,
                    apart,
                    commands: commands::unit_tests(repo, &repo.units.list[index]),
                }
            }
            _ => continue,
        };
        out.insert(note.id.clone(), tested);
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

/// The sentence about the unit tests of some code: how many are written
/// `inline`, in its own files, and how many stand `apart`, in files of their
/// own, each with where that is. `None` without any.
fn own_tests(inline: (usize, &str), apart: (usize, &str)) -> Option<String> {
    let first = |tests: usize, at: &str| format!("{} {at}", count(tests, "test"));
    match (inline, apart) {
        ((0, _), (0, _)) => None,
        ((tests, files), (0, _)) => Some(first(tests, &format!("inline in {files}."))),
        ((0, _), (tests, files)) => Some(first(tests, &format!("in {files}."))),
        ((tests, files), (more, others)) => Some(format!(
            "{}, and {more} in {others}.",
            first(tests, &format!("inline in {files}"))
        )),
    }
}

impl RenderCtx<'_> {
    /// Whether the `Tested by` section of the note `id` names a test. False
    /// for a note of any kind but module, type and crate.
    pub(crate) fn tested(&self, id: &str) -> bool {
        self.tested.get(id).is_some_and(Tested::names_a_test)
    }

    /// The test files the `Tested by` section of the note `id` lists, which
    /// are sources of the note beside its own.
    pub(crate) fn test_sources(&self, id: &str) -> &[String] {
        match self.tested.get(id) {
            Some(Tested::Code { near, .. }) => &near.files,
            _ => &[],
        }
    }

    /// The `Tested by` section of the note `id`: the tests that reach its
    /// code and the commands that run them, or why there are none.
    pub(super) fn tested_by(&self, id: &str) -> String {
        let Some(tested) = self.tested.get(id) else {
            return String::new();
        };
        let mut parts: Vec<String> = Vec::new();
        let (lines, commands) = match tested {
            Tested::Code { inline_files, near } => {
                if !tested.names_a_test() {
                    return if near.reached { NO_NEAR_TEST } else { NO_TEST }.to_string();
                }
                let inline: Vec<String> = inline_files.iter().map(|f| path_span(f)).collect();
                let mut apart: Vec<String> = near
                    .unit_files
                    .iter()
                    .take(MAX_UNIT_FILES)
                    .map(|f| path_span(f))
                    .collect();
                let more = near.unit_files.len() - apart.len();
                if more > 0 {
                    apart.push(format!("{more} more"));
                }
                parts.extend(own_tests(
                    (near.inline_tests, &join_and(&inline)),
                    (near.unit_file_tests, &join_and(&apart)),
                ));
                (self.listed_files(&near.files, near.more), &near.commands)
            }
            Tested::Unit {
                suites,
                inline,
                apart,
                commands,
            } => {
                let unit = self.unit_of_crate(id);
                let noun = unit.map_or("crate", |u| unit_noun(u.language));
                let sources = format!("the {noun}'s source files");
                let beside = if *inline > 0 {
                    "test files beside them".to_string()
                } else {
                    format!("test files beside {sources}")
                };
                parts.extend(own_tests((*inline, &sources), (*apart, &beside)));
                let mut links: Vec<(String, String)> = suites
                    .iter()
                    .filter_map(|s| Some((self.name(s), self.link(s)?)))
                    .collect();
                links.sort_by_key(|(name, _)| name.to_lowercase());
                let lines = links
                    .into_iter()
                    .map(|(_, link)| format!("- {link}"))
                    .collect();
                (lines, commands)
            }
        };
        if !lines.is_empty() {
            parts.push(lines.join("\n"));
        }
        if !commands.is_empty() {
            parts.push(format!("```sh\n{}\n```", commands.join("\n")));
        }
        parts.join("\n\n")
    }

    /// One line for each suite that holds some of the test files `files`,
    /// with the files it holds, a line for each file of no suite, and the
    /// count of the files left out.
    fn listed_files(&self, files: &[String], more: usize) -> Vec<String> {
        let mut by_suite: Vec<(Option<String>, Vec<String>)> = Vec::new();
        for file in files {
            let suite = self
                .plan
                .suites
                .iter()
                .find(|s| s.files.contains(file))
                .and_then(|s| self.link(&s.id));
            let name = path_span(file);
            match by_suite
                .iter_mut()
                .find(|(s, _)| suite.is_some() && *s == suite)
            {
                Some((_, names)) => names.push(name),
                None => by_suite.push((suite, vec![name])),
            }
        }
        let mut lines: Vec<String> = by_suite
            .into_iter()
            .map(|(suite, names)| match suite {
                Some(link) => format!("- {link} — {}", names.join(", ")),
                None => format!("- {}", names.join(", ")),
            })
            .collect();
        if more > 0 {
            lines.push(format!("- and {more} more"));
        }
        lines
    }

    fn unit_of_crate(&self, id: &str) -> Option<&crate::units::Unit> {
        let name = id.strip_prefix("crate:")?;
        self.repo.units.by_name(name)
    }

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
        let whose = format!(
            "the {} {}",
            path_span(&unit.package),
            unit_noun(unit.language)
        );
        match &suite.place {
            Place::Folder(folder) => format!(
                "Tests of {whose} in {}: {}, {}.",
                path_span(folder),
                count(suite.files.len(), "file"),
                count(suite.tests, "test")
            ),
            Place::File(path) if suite.files.len() > 1 => format!(
                "Tests of {whose} in {} and the files it holds as modules: {}, {}.",
                path_span(path),
                count(suite.files.len(), "file"),
                count(suite.tests, "test")
            ),
            Place::File(path) => format!(
                "Tests of {whose} in {}: {}.",
                path_span(path),
                count(suite.tests, "test")
            ),
            Place::Loose(_) => format!(
                "Tests beside the code of {whose}: {}, {}.",
                count(suite.files.len(), "file"),
                count(suite.tests, "test")
            ),
        }
    }

    /// The `Tests` section lists the first [`MAX_FILES_LISTED`] files of the
    /// suite and counts the rest. The note's sources are chosen by the plan.
    pub(super) fn render_suite(&self, doc: &mut Doc, note: &Planned, id: &str) {
        let Some(suite) = self.suite(id) else {
            return;
        };
        doc.section(
            "Source",
            note.sources
                .iter()
                .map(|path| format!("- {} — test file", path_span(path)))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let held: Vec<&TestFile> = suite
            .files
            .iter()
            .filter_map(|path| self.test_file(path))
            .collect();
        let mut entries: Vec<String> = held
            .iter()
            .take(MAX_FILES_LISTED)
            .map(|file| {
                let mut entry = format!(
                    "- {} — {}",
                    path_span(&file.path),
                    count(file.tests.len(), "test")
                );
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
        if held.len() > MAX_FILES_LISTED {
            entries.push(format!("- and {} more", held.len() - MAX_FILES_LISTED));
        }
        doc.section("Tests", entries.join("\n"));
        doc.section("Protects", self.protects(suite));
        let unit = &self.repo.units.list[suite.unit];
        doc.section(
            "See also",
            self.see_also(&[
                self.link(&format!("crate:{}", unit.name)),
                self.link("ops:testing"),
            ]),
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
                Tested::Code { near, .. } => near.files.iter().any(|f| files.contains(f.as_str())),
                Tested::Unit { .. } => false,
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

    /// The guide to the tests: the scripts and settings that run them, the
    /// commands, the counts and the files no test reaches, and the suites.
    pub(super) fn render_testing(&self, doc: &mut Doc, note: &Planned) {
        let role = |path: &str| match path.rsplit_once('.').map_or("", |(_, e)| e) {
            "ps1" | "sh" | "cmd" | "bat" => "test script",
            "md" | "txt" => "test notes",
            _ => "test runner configuration",
        };
        doc.section(
            "Source",
            note.sources
                .iter()
                .map(|path| format!("- {} — {}", path_span(path), role(path)))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let map = &self.repo.tests;
        let mut fences: Vec<String> = Vec::new();
        // Only the test lines of the operations commands; no source of this
        // note changes them.
        let commands: Vec<String> = commands::operations(self.repo, &[])
            .into_iter()
            .filter(|c| c.label == Some(Label::Test))
            .map(|c| c.line)
            .collect();
        if !commands.is_empty() {
            fences.push(format!("```sh\n{}\n```", commands.join("\n")));
        }
        let mut counts = vec![
            format!("Files with tests: {}", map.test_files.len()),
            format!("Tests: {}", map.tests_total),
            format!("Source files no test reaches: {}", map.untested.len()),
        ];
        counts.extend(map.untested.iter().take(MAX_UNREACHED).cloned());
        if map.untested.len() > MAX_UNREACHED {
            counts.push(format!("and {} more", map.untested.len() - MAX_UNREACHED));
        }
        fences.push(format!("```text\n{}\n```", counts.join("\n")));
        doc.section("How it works", fences.join("\n\n"));
        let mut suites: Vec<(String, String)> = self
            .plan
            .suites
            .iter()
            .filter_map(|s| {
                let link = self.link(&s.id)?;
                Some((
                    self.name(&s.id),
                    format!("- {link} — {}", count(s.tests, "test")),
                ))
            })
            .collect();
        suites.sort_by_key(|(name, _)| name.to_lowercase());
        doc.section(
            "Depends on",
            suites
                .into_iter()
                .map(|(_, line)| line)
                .collect::<Vec<_>>()
                .join("\n"),
        );
        doc.section("See also", self.see_also(&[self.link("ops:build")]));
    }
}
