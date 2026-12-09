//! The notes of continuous integration: one for each GitHub Actions
//! workflow file, and the guide from push to release.
//!
//! Everything a workflow file says is put into a note inside a code span
//! ([`span`]) or a diagram label ([`node_label`]), so that no name, pattern
//! or command in a file can read as a link, a heading, a tag or the end of
//! a code block.

use cw_parse::{Job, Step, Trigger};
use cw_vault::lint::is_line_ref;

use super::{Doc, RenderCtx};
use crate::commands::Label;
use crate::plan::Planned;
use crate::suites::unit_of_file;
use crate::words::{count, join_and};
use crate::workflows::{
    MAX_JOBS_LISTED, MAX_STEPS_LISTED, Target, WorkflowItem, is_invisible, step_lines,
};

/// Characters a step description keeps before it is cut.
const MAX_STEP_CHARS: usize = 80;
/// Characters a code span of a text from a workflow file keeps.
const MAX_QUOTED_CHARS: usize = 120;
/// Characters a diagram label keeps.
const MAX_LABEL_CHARS: usize = 60;

/// `text` as one line, its line ends, tabs and runs of spaces made single
/// spaces.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || is_invisible(c) {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` in a code span, whatever it holds: a backtick becomes an
/// apostrophe, a line break a space, an empty text `(empty)`, and a text
/// that would read as a file with a line number gets a space at its end.
pub(super) fn span(text: &str) -> String {
    let mut flat = one_line(&text.replace('`', "'"));
    if flat.is_empty() {
        flat = "(empty)".into();
    }
    if is_line_ref(&flat) {
        flat.push(' ');
    }
    format!("`{flat}`")
}

/// A text the workflow file holds, in a code span of at most
/// [`MAX_QUOTED_CHARS`] characters.
fn quoted(text: &str) -> String {
    span(&cut(text, MAX_QUOTED_CHARS))
}

/// `text` cut to `limit` characters, with an ellipsis when it was cut.
fn cut(text: &str, limit: usize) -> String {
    let flat = one_line(text);
    if flat.chars().count() <= limit {
        return flat;
    }
    let mut short: String = flat.chars().take(limit).collect();
    short.push('…');
    short
}

/// A label of a diagram node: nothing in it ends the quoted label, the
/// line or the block.
fn node_label(text: &str, fallback: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| {
            if c.is_control()
                || is_invisible(c)
                || matches!(
                    c,
                    '"' | '\''
                        | '`'
                        | '['
                        | ']'
                        | '{'
                        | '}'
                        | '('
                        | ')'
                        | '<'
                        | '>'
                        | '|'
                        | ';'
                        | '#'
                        | '%'
                        | '&'
                        | '\\'
                )
            {
                ' '
            } else {
                c
            }
        })
        .collect();
    let flat = one_line(&cleaned);
    let label: String = flat.chars().take(MAX_LABEL_CHARS).collect();
    if label.is_empty() {
        fallback.to_string()
    } else {
        label
    }
}

/// A sentence of the parser's, as one plain line that ends in a full stop.
fn sentence(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| {
            if matches!(c, '[' | ']' | '#' | '`' | '|') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let flat = one_line(&cleaned);
    if flat.ends_with('.') {
        flat
    } else {
        format!("{flat}.")
    }
}

/// The names of the labels of a list of steps, once each.
fn label_words(labels: &[Label]) -> Vec<&'static str> {
    labels.iter().map(|l| l.word()).collect()
}

impl RenderCtx<'_> {
    /// The summary of a workflow note.
    pub(super) fn workflow_summary(&self, path: &str) -> String {
        let Some(item) = self.repo.workflows.by_path(path) else {
            return String::new();
        };
        if item.workflow.problem.is_some() {
            return format!(
                "GitHub Actions workflow in {}, which CodeWiki could not read.",
                span(path)
            );
        }
        let jobs = count(item.workflow.jobs.len(), "job");
        let events: Vec<String> = item.events().into_iter().map(quoted).collect();
        if events.is_empty() {
            format!(
                "GitHub Actions workflow in {}: {jobs}, with no trigger.",
                span(path)
            )
        } else {
            format!(
                "GitHub Actions workflow in {}: {jobs}, started by {}.",
                span(path),
                join_and(&events)
            )
        }
    }

    /// The link to the note of the unit with index `at` in the unit list,
    /// or its name.
    fn unit_text(&self, at: usize) -> String {
        let unit = &self.repo.units.list[at];
        self.link(&format!("crate:{}", unit.name))
            .or_else(|| self.link(&format!("unit:{}", unit.name)))
            .unwrap_or_else(|| quoted(&unit.package))
    }

    /// The link to the note that covers the file `path`: the suite that
    /// holds it, the folder or unit of the file-level map, or the unit.
    fn file_link(&self, path: &str) -> Option<String> {
        let suite = self
            .plan
            .suites
            .iter()
            .find(|s| s.files.iter().any(|f| f == path))
            .and_then(|s| self.link(&s.id));
        let held = |files: &[crate::filemap::SourceFile],
                    sources: &[crate::filemap::SourceFile]| {
            files.iter().chain(sources).any(|f| f.path == path)
        };
        suite
            .or_else(|| {
                let folder = self
                    .plan
                    .files
                    .folders
                    .iter()
                    .find(|f| held(&f.files, &f.sources))?;
                self.link(&format!("dir:{}", folder.dir))
            })
            .or_else(|| {
                let unit = self
                    .plan
                    .files
                    .units
                    .iter()
                    .find(|u| held(&u.files, &u.sources))?;
                self.link(&format!("unit:{}", unit.name))
            })
            .or_else(|| {
                let at = unit_of_file(&self.repo.units, path)?;
                let unit = &self.repo.units.list[at];
                self.link(&format!("crate:{}", unit.name))
                    .or_else(|| self.link(&format!("unit:{}", unit.name)))
            })
    }

    fn target_text(&self, target: &Target) -> String {
        match target {
            Target::Unit(at) => self.unit_text(*at),
            Target::File(path) => self.file_link(path).unwrap_or_else(|| span(path)),
        }
    }

    /// The `Triggers` section: a bullet for each event.
    fn triggers(&self, item: &WorkflowItem) -> String {
        if item.workflow.triggers.is_empty() {
            return "The file names no trigger.".into();
        }
        item.workflow
            .triggers
            .iter()
            .map(trigger_line)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The `Jobs` section: the diagram of the `needs` of the jobs, when
    /// there are any, and a bullet for each job with its steps below.
    fn jobs(&self, item: &WorkflowItem) -> String {
        let jobs = &item.workflow.jobs;
        let mut parts: Vec<String> = Vec::new();
        if !item.workflow.env.is_empty() {
            parts.push(format!(
                "Environment variables for every job: {}.",
                join_and(
                    &item
                        .workflow
                        .env
                        .iter()
                        .map(|n| quoted(n))
                        .collect::<Vec<_>>()
                )
            ));
        }
        if jobs.is_empty() {
            parts.push("The file names no job.".into());
            return parts.join("\n\n");
        }
        let listed = &jobs[..jobs.len().min(MAX_JOBS_LISTED)];
        if listed.iter().any(|j| !j.needs.is_empty()) {
            let mut diagram = String::from("```mermaid\nflowchart LR\n");
            for (i, job) in listed.iter().enumerate() {
                diagram.push_str(&format!(
                    "    n{i}[\"{}\"]\n",
                    node_label(&job.id, &format!("job {}", i + 1))
                ));
            }
            for (b, job) in listed.iter().enumerate() {
                let mut seen: Vec<usize> = Vec::new();
                for need in &job.needs {
                    if let Some(a) = listed.iter().position(|j| &j.id == need)
                        && !seen.contains(&a)
                    {
                        seen.push(a);
                        diagram.push_str(&format!("    n{a} --> n{b}\n"));
                    }
                }
            }
            diagram.push_str("```");
            parts.push(diagram);
        }
        let mut lines: Vec<String> = Vec::new();
        for job in listed {
            lines.push(self.job_lines(job));
        }
        if jobs.len() > listed.len() {
            lines.push(format!("- and {} more", jobs.len() - listed.len()));
        }
        parts.push(lines.join("\n"));
        parts.join("\n\n")
    }

    /// The bullet of a job and the bullets of its steps.
    fn job_lines(&self, job: &Job) -> String {
        let facts = self.repo.workflows.job_facts(job, &self.repo.units);
        let mut head = quoted(&job.id);
        if let Some(name) = job.name.as_deref().filter(|n| *n != job.id) {
            head.push_str(&format!(" ({})", quoted(name)));
        }
        let spans = |names: &[String]| -> String {
            join_and(&names.iter().map(|n| quoted(n)).collect::<Vec<_>>())
        };
        let mut facts_of: Vec<String> = Vec::new();
        if let Some(runs_on) = &job.runs_on {
            facts_of.push(format!("Runs on {}.", quoted(runs_on)));
        }
        if !job.needs.is_empty() {
            facts_of.push(format!("Needs {}.", spans(&job.needs)));
        }
        if !job.matrix.is_empty() {
            // A matrix that is one expression has no key.
            let axes: Vec<String> = job
                .matrix
                .iter()
                .map(|(key, values)| {
                    if key.is_empty() {
                        quoted(values)
                    } else {
                        format!("{} = {}", quoted(key), quoted(values))
                    }
                })
                .collect();
            facts_of.push(format!("Matrix: {}.", axes.join("; ")));
        }
        if let Some(uses) = &job.uses {
            let called = self
                .repo
                .workflows
                .called(uses)
                .and_then(|w| self.link(&w.id))
                .unwrap_or_else(|| quoted(uses));
            facts_of.push(format!("Calls {called}."));
        }
        if !facts.labels.is_empty() {
            let words: Vec<String> = label_words(&facts.labels)
                .into_iter()
                .map(str::to_string)
                .collect();
            facts_of.push(format!("Step labels: {}.", join_and(&words)));
        }
        let mut targets: Vec<String> = Vec::new();
        for target in &facts.targets {
            let text = self.target_text(target);
            if !targets.contains(&text) {
                targets.push(text);
            }
        }
        if !targets.is_empty() {
            facts_of.push(format!("Points at {}.", join_and(&targets)));
        }
        // `inherit` is no name: the job passes on all the secrets it can.
        let names: Vec<String> = job
            .secrets
            .iter()
            .filter(|s| *s != "inherit")
            .cloned()
            .collect();
        if names.len() < job.secrets.len() {
            facts_of.push("Passes on all its secrets.".into());
        }
        if !names.is_empty() {
            facts_of.push(format!("Secrets: {}.", spans(&names)));
        }
        if !job.env.is_empty() {
            facts_of.push(format!("Environment variables: {}.", spans(&job.env)));
        }
        let mut out = if facts_of.is_empty() {
            format!("- {head}")
        } else {
            format!("- {head}: {}", facts_of.join(" "))
        };
        for (step, commands) in job.steps.iter().zip(&facts.steps).take(MAX_STEPS_LISTED) {
            let mut labels: Vec<Label> = Vec::new();
            for label in commands.iter().filter_map(|c| c.label) {
                if !labels.contains(&label) {
                    labels.push(label);
                }
            }
            out.push_str(&format!("\n  - {}", step_text(step)));
            if !labels.is_empty() {
                out.push_str(&format!(" — {}", label_words(&labels).join(", ")));
            }
        }
        if job.steps.len() > MAX_STEPS_LISTED {
            out.push_str(&format!(
                "\n  - and {} more",
                job.steps.len() - MAX_STEPS_LISTED
            ));
        }
        out
    }

    /// The note of a workflow file.
    pub(super) fn render_workflow(&self, doc: &mut Doc, note: &Planned, path: &str) {
        let Some(item) = self.repo.workflows.by_path(path) else {
            return;
        };
        doc.section(
            "Source",
            note.sources
                .iter()
                .map(|source| {
                    let role = if source == path {
                        "workflow file"
                    } else {
                        "local action"
                    };
                    format!("- {} — {role}", span(source))
                })
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let mut tested = false;
        if let Some(problem) = &item.workflow.problem {
            doc.section(
                "Jobs",
                format!("CodeWiki could not read this file: {}", sentence(problem)),
            );
        } else {
            doc.section("Triggers", self.triggers(item));
            doc.section("Jobs", self.jobs(item));
            tested = item.workflow.jobs.iter().any(|job| {
                job.steps
                    .iter()
                    .flat_map(step_lines)
                    .any(|c| c.label == Some(Label::Test))
            });
        }
        doc.section(
            "See also",
            self.see_also(&[
                self.link("ops:push-to-release"),
                if tested {
                    self.link("ops:testing")
                } else {
                    None
                },
                self.link("ops:build"),
            ]),
        );
    }

    /// The guide from push to release.
    pub(super) fn render_push_to_release(&self, doc: &mut Doc, note: &Planned) {
        let dependabot = self.repo.workflows.dependabot.as_deref();
        doc.section(
            "Source",
            note.sources
                .iter()
                .map(|source| {
                    let role = if Some(source.as_str()) == dependabot {
                        "Dependabot configuration"
                    } else if source.starts_with(".github/workflows/") {
                        "workflow file"
                    } else {
                        "local action no workflow uses"
                    };
                    format!("- {} — {role}", span(source))
                })
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let workflows = &self.repo.workflows.workflows;
        let mut events: Vec<&str> = Vec::new();
        for item in workflows {
            for event in item.events() {
                if !events.contains(&event) {
                    events.push(event);
                }
            }
        }
        let mut diagram = String::from("```mermaid\nflowchart LR\n");
        for (i, event) in events.iter().enumerate() {
            diagram.push_str(&format!(
                "    e{i}[\"{}\"]\n",
                node_label(event, &format!("event {}", i + 1))
            ));
        }
        for (i, item) in workflows.iter().enumerate() {
            diagram.push_str(&format!(
                "    w{i}[\"{}\"]\n",
                node_label(item.file_name(), &format!("workflow {}", i + 1))
            ));
        }
        for (i, item) in workflows.iter().enumerate() {
            for event in item.events() {
                if let Some(at) = events.iter().position(|e| *e == event) {
                    diagram.push_str(&format!("    e{at} --> w{i}\n"));
                }
            }
        }
        for (i, item) in workflows.iter().enumerate() {
            for called in &item.called {
                if let Some(at) = workflows.iter().position(|w| w.path == called) {
                    diagram.push_str(&format!("    w{i} --> w{at}\n"));
                }
            }
        }
        diagram.push_str("```");
        doc.section("How it works", diagram);
        let lines: Vec<String> = workflows
            .iter()
            .filter_map(|item| {
                let link = self.link(&item.id)?;
                let events: Vec<String> = item.events().into_iter().map(quoted).collect();
                Some(if events.is_empty() {
                    format!("- {link} — no trigger")
                } else {
                    format!("- {link} — started by {}", join_and(&events))
                })
            })
            .collect();
        doc.section("Depends on", lines.join("\n"));
        doc.section(
            "See also",
            self.see_also(&[self.link("ops:build"), self.link("ops:testing")]),
        );
    }
}

/// The bullet of one event of the `on:` of a workflow.
fn trigger_line(trigger: &Trigger) -> String {
    let mut parts: Vec<String> = Vec::new();
    // The keys of the filters come from the parser's fixed list.
    for (key, values) in &trigger.filters {
        let values: Vec<String> = values.iter().map(|v| quoted(v)).collect();
        if values.is_empty() {
            parts.push(key.clone());
        } else {
            parts.push(format!("{key}: {}", values.join(", ")));
        }
    }
    if !trigger.inputs.is_empty() {
        let names: Vec<String> = trigger.inputs.iter().map(|n| quoted(n)).collect();
        parts.push(format!("inputs: {}", names.join(", ")));
    }
    if !trigger.secrets.is_empty() {
        let names: Vec<String> = trigger.secrets.iter().map(|n| quoted(n)).collect();
        parts.push(format!("secrets: {}", names.join(", ")));
    }
    if parts.is_empty() {
        format!("- {}", quoted(&trigger.event))
    } else {
        format!("- {} — {}.", quoted(&trigger.event), parts.join("; "))
    }
}

/// What a step is called in a note: its name, else the action it uses,
/// else its first command.
fn step_text(step: &Step) -> String {
    if let Some(name) = &step.name {
        return span(&cut(name, MAX_STEP_CHARS));
    }
    if let Some(uses) = &step.uses {
        return span(&cut(uses, MAX_STEP_CHARS));
    }
    let first = step_lines(step)
        .into_iter()
        .next()
        .map(|c| c.text)
        .or_else(|| {
            step.run
                .as_deref()?
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))
                .map(str::to_string)
        });
    match first {
        Some(text) => span(&cut(&text, MAX_STEP_CHARS)),
        None => "an unnamed step".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_and_a_label_turn_invisible_and_direction_characters_into_spaces() {
        for c in [
            '\u{ad}', '\u{61c}', '\u{200b}', '\u{200f}', '\u{2028}', '\u{202e}', '\u{2060}',
            '\u{2064}', '\u{2066}', '\u{2069}', '\u{feff}', '\u{fff9}', '\u{fffb}',
        ] {
            assert_eq!(span(&format!("a{c}b")), "`a b`", "{c:?}");
            assert_eq!(node_label(&format!("a{c}b"), "x"), "a b", "{c:?}");
        }
        assert_eq!(span("a`b\tc\nd"), "`a'b c d`");
        assert_eq!(span(""), "`(empty)`");
        assert_eq!(span("src/main.rs:12"), "`src/main.rs:12 `");
        assert_eq!(
            quoted(&"x".repeat(500)).chars().count(),
            MAX_QUOTED_CHARS + 3
        );
    }
}
