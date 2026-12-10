//! The notes of continuous integration: one for each GitHub Actions
//! workflow file, and the guide from push to release.
//!
//! Everything a workflow file says is put into a note inside a code span
//! ([`span`]) or a diagram label ([`node_label`]), so that no name, pattern
//! or command in a file can read as a link, a heading, a tag or the end of
//! a code block.

use std::collections::{HashMap, HashSet};

use cw_parse::{Job, Step, Trigger, Workflow};

use super::{Doc, RenderCtx};
use crate::commands::Label;
use crate::plan::{Planned, Subject};
use crate::suites::unit_of_file;
use crate::words::{count, join_and, one_line, span};
use crate::workflows::{
    MAX_JOBS_LISTED, MAX_NAMES_LISTED, MAX_STEPS_LISTED, Target, WorkflowItem, is_invisible,
    step_lines,
};

/// Characters a step description keeps before it is cut.
const MAX_STEP_CHARS: usize = 80;
/// Characters a code span of a text from a workflow file keeps.
const MAX_QUOTED_CHARS: usize = 120;
/// Characters a diagram label keeps.
const MAX_LABEL_CHARS: usize = 60;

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

/// The first [`MAX_NAMES_LISTED`] of `items` as one line, each shaped by
/// `shape`: `a, b, and c` when all of them fit, else the listed ones with
/// `and N more` after them.
fn list_and<T>(items: &[T], shape: impl Fn(&T) -> String) -> String {
    if items.len() <= MAX_NAMES_LISTED {
        join_and(&items.iter().map(shape).collect::<Vec<_>>())
    } else {
        list_with(items, shape, ", ")
    }
}

/// The first [`MAX_NAMES_LISTED`] of `items` joined with `sep`, and
/// `and N more` after them when there are more.
fn list_with<T>(items: &[T], shape: impl Fn(&T) -> String, sep: &str) -> String {
    let listed: Vec<String> = items.iter().take(MAX_NAMES_LISTED).map(shape).collect();
    let mut text = listed.join(sep);
    if items.len() > MAX_NAMES_LISTED {
        text.push_str(&format!("{sep}and {} more", items.len() - MAX_NAMES_LISTED));
    }
    text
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
        let events = item.events();
        // The file's own name for the workflow, when it gives one.
        let named = item
            .workflow
            .name
            .as_deref()
            .filter(|name| !one_line(name).is_empty())
            .map(|name| format!(", named {}", quoted(name)))
            .unwrap_or_default();
        if events.is_empty() {
            format!(
                "GitHub Actions workflow in {}{named}: {jobs}, with no trigger.",
                span(path)
            )
        } else {
            format!(
                "GitHub Actions workflow in {}{named}: {jobs}, started by {}.",
                span(path),
                list_and(&events, |e| quoted(e))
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

    /// The ids of the notes that cover each file, in the order a link prefers
    /// them: the note of the file itself (a module, else a type), a suite
    /// that holds it, the note of its folder, the note of its unit.
    fn file_notes(&self) -> &HashMap<String, Vec<String>> {
        self.file_notes.get_or_init(|| {
            let mut map: HashMap<String, Vec<String>> = HashMap::new();
            let mut add = |path: &str, id: &str| {
                let ids = map.entry(path.to_string()).or_default();
                if !ids.iter().any(|known| known == id) {
                    ids.push(id.to_string());
                }
            };
            for module in [true, false] {
                for note in &self.plan.notes {
                    let own = match &note.subject {
                        Subject::Module(_) => module,
                        Subject::Type(_) => !module,
                        _ => false,
                    };
                    if own {
                        note.sources.iter().for_each(|path| add(path, &note.id));
                    }
                }
            }
            for suite in &self.plan.suites {
                suite.files.iter().for_each(|path| add(path, &suite.id));
            }
            for folder in &self.plan.files.folders {
                let id = format!("dir:{}", folder.dir);
                for file in folder.files.iter().chain(&folder.sources) {
                    add(&file.path, &id);
                }
            }
            for unit in &self.plan.files.units {
                let id = format!("unit:{}", unit.name);
                for file in unit.files.iter().chain(&unit.sources) {
                    add(&file.path, &id);
                }
            }
            map
        })
    }

    /// The link to the most specific note that covers the file `path`: its
    /// own note, a suite that holds it, the note of its folder, of its unit
    /// in the file-level map, or of its unit.
    fn file_link(&self, path: &str) -> Option<String> {
        self.file_notes()
            .get(path)
            .and_then(|ids| ids.iter().find_map(|id| self.link(id)))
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
        let triggers = &item.workflow.triggers;
        let mut lines: Vec<String> = triggers
            .iter()
            .take(MAX_NAMES_LISTED)
            .map(trigger_line)
            .collect();
        if triggers.len() > MAX_NAMES_LISTED {
            lines.push(format!("- and {} more", triggers.len() - MAX_NAMES_LISTED));
        }
        lines.join("\n")
    }

    /// The `Jobs` section: the diagram of the `needs` of the jobs, when
    /// there are any, and a bullet for each job with its steps below.
    fn jobs(&self, item: &WorkflowItem) -> String {
        let jobs = &item.workflow.jobs;
        let mut parts: Vec<String> = Vec::new();
        if !item.workflow.env.is_empty() {
            parts.push(format!(
                "Environment variables for every job: {}.",
                list_and(&item.workflow.env, |n| quoted(n))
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
            lines.push(self.job_lines(item.workflow, job));
        }
        if jobs.len() > listed.len() {
            lines.push(format!("- and {} more", jobs.len() - listed.len()));
        }
        parts.push(lines.join("\n"));
        parts.join("\n\n")
    }

    /// The bullet of a job and the bullets of its steps.
    fn job_lines(&self, workflow: &Workflow, job: &Job) -> String {
        let facts = self
            .repo
            .workflows
            .job_facts(workflow, job, &self.repo.units);
        let mut head = quoted(&job.id);
        if let Some(name) = job.name.as_deref().filter(|n| *n != job.id) {
            head.push_str(&format!(" ({})", quoted(name)));
        }
        let spans = |names: &[String]| -> String { list_and(names, |n| quoted(n)) };
        let mut facts_of: Vec<String> = Vec::new();
        if let Some(runs_on) = &job.runs_on {
            facts_of.push(format!("Runs on {}.", quoted(runs_on)));
        }
        if !job.needs.is_empty() {
            facts_of.push(format!("Needs {}.", spans(&job.needs)));
        }
        if !job.matrix.is_empty() {
            // A matrix that is one expression has no key.
            let axes = list_with(
                &job.matrix,
                |(key, values)| {
                    if key.is_empty() {
                        quoted(values)
                    } else {
                        format!("{} = {}", quoted(key), quoted(values))
                    }
                },
                "; ",
            );
            facts_of.push(format!("Matrix: {axes}."));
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
        let mut seen: HashSet<String> = HashSet::new();
        for target in &facts.targets {
            let text = self.target_text(target);
            if seen.insert(text.clone()) {
                targets.push(text);
            }
        }
        if !targets.is_empty() {
            facts_of.push(format!("Points at {}.", list_and(&targets, String::clone)));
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
        let mut sources: Vec<String> = note
            .sources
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
            .collect();
        let unused = self.repo.workflows.unused_actions.len();
        if unused > MAX_NAMES_LISTED {
            // The actions are listed before the workflow files.
            let at = usize::from(dependabot.is_some()) + MAX_NAMES_LISTED;
            sources.insert(
                at.min(sources.len()),
                format!(
                    "- and {} more local actions no workflow uses",
                    unused - MAX_NAMES_LISTED
                ),
            );
        }
        doc.section("Source", sources.join("\n"));
        let workflows = &self.repo.workflows.workflows;
        // The diagram holds at most MAX_JOBS_LISTED nodes. The workflows are
        // taken in order, each with the events that start it (at most
        // MAX_NAMES_LISTED of them), until one does not fit.
        let mut events: Vec<&str> = Vec::new();
        let mut event_at: HashMap<&str, usize> = HashMap::new();
        let mut every_event: HashSet<&str> = HashSet::new();
        let mut drawn_workflows = 0;
        for (i, item) in workflows.iter().enumerate() {
            let of_item = item.events();
            every_event.extend(of_item.iter().copied());
            if drawn_workflows < i {
                continue;
            }
            let shown = &of_item[..of_item.len().min(MAX_NAMES_LISTED)];
            let added = shown
                .iter()
                .filter(|event| !event_at.contains_key(**event))
                .count();
            if drawn_workflows + 1 + events.len() + added > MAX_JOBS_LISTED {
                continue;
            }
            for event in shown {
                if !event_at.contains_key(event) {
                    event_at.insert(event, events.len());
                    events.push(event);
                }
            }
            drawn_workflows += 1;
        }
        let drawn_events = events.len();
        let drawn = &workflows[..drawn_workflows];
        let workflow_at: HashMap<&str, usize> = drawn
            .iter()
            .enumerate()
            .map(|(i, item)| (item.path, i))
            .collect();
        // Events that start the same drawn workflows are one node, named by
        // the events in the order they first appear.
        let mut groups: Vec<Vec<&str>> = Vec::new();
        let mut group_starts: Vec<Vec<usize>> = Vec::new();
        let mut group_of: Vec<usize> = Vec::new();
        for event in &events {
            let starts: Vec<usize> = drawn
                .iter()
                .enumerate()
                .filter(|(_, item)| item.events().contains(event))
                .map(|(i, _)| i)
                .collect();
            let at = match group_starts.iter().position(|known| *known == starts) {
                Some(at) => at,
                None => {
                    group_starts.push(starts);
                    groups.push(Vec::new());
                    groups.len() - 1
                }
            };
            groups[at].push(event);
            group_of.push(at);
        }
        let mut diagram = String::from("```mermaid\nflowchart LR\n");
        for (i, group) in groups.iter().enumerate() {
            diagram.push_str(&format!(
                "    e{i}[\"{}\"]\n",
                node_label(&group.join(", "), &format!("event {}", i + 1))
            ));
        }
        for (i, item) in drawn.iter().enumerate() {
            diagram.push_str(&format!(
                "    w{i}[\"{}\"]\n",
                node_label(item.file_name(), &format!("workflow {}", i + 1))
            ));
        }
        for (i, item) in drawn.iter().enumerate() {
            let mut arrows: Vec<usize> = Vec::new();
            for event in item.events() {
                if let Some(&at) = event_at.get(event) {
                    let group = group_of[at];
                    if !arrows.contains(&group) {
                        arrows.push(group);
                        diagram.push_str(&format!("    e{group} --> w{i}\n"));
                    }
                }
            }
        }
        for (i, item) in drawn.iter().enumerate() {
            for called in &item.called {
                if let Some(&at) = workflow_at.get(called.as_str()) {
                    diagram.push_str(&format!("    w{i} --> w{at}\n"));
                }
            }
        }
        diagram.push_str("```");
        let left_out: Vec<String> = [
            (every_event.len() - drawn_events, "event"),
            (workflows.len() - drawn_workflows, "workflow"),
        ]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, noun)| count(n, noun))
        .collect();
        if !left_out.is_empty() {
            diagram.push_str(&format!(
                "\n\nThe diagram leaves out {}.",
                join_and(&left_out)
            ));
        }
        doc.section("How it works", diagram);
        let lines: Vec<String> = workflows
            .iter()
            .filter_map(|item| {
                let link = self.link(&item.id)?;
                let events = item.events();
                Some(if events.is_empty() {
                    format!("- {link} — no trigger")
                } else {
                    format!("- {link} — started by {}", list_and(&events, |e| quoted(e)))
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
        if values.is_empty() {
            parts.push(key.clone());
        } else {
            parts.push(format!("{key}: {}", list_with(values, |v| quoted(v), ", ")));
        }
    }
    if !trigger.inputs.is_empty() {
        parts.push(format!(
            "inputs: {}",
            list_with(&trigger.inputs, |n| quoted(n), ", ")
        ));
    }
    if !trigger.secrets.is_empty() {
        parts.push(format!(
            "secrets: {}",
            list_with(&trigger.secrets, |n| quoted(n), ", ")
        ));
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
    fn a_list_in_one_line_stops_at_twenty_names_and_counts_the_rest() {
        let names = |n: usize| (0..n).map(|i| format!("n{i}")).collect::<Vec<_>>();
        let same = |s: &String| s.clone();
        assert_eq!(list_and(&names(2), same), "n0 and n1");
        let twenty = list_and(&names(20), same);
        assert!(twenty.ends_with(", and n19"), "{twenty}");
        let many = list_and(&names(5_000), same);
        assert!(many.ends_with(", n19, and 4980 more"), "{many}");
        assert_eq!(many.matches(", ").count(), 20, "{many}");
        assert_eq!(
            list_with(&names(22), same, "; "),
            format!("{}; and 2 more", names(20).join("; "))
        );
    }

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
