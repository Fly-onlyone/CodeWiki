//! The GitHub Actions workflows of a repository as the planner and the
//! renderer share them: which local actions and reusable workflows each one
//! uses, the command lines of its steps, and the units and files those
//! commands point at.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use cw_parse::{Job, RepoFacts, Step, Workflow};

use crate::commands::{Label, label_of_line, without_prefixes, words_of};
use crate::units::Units;

/// Jobs a workflow note lists before it counts the rest.
pub(crate) const MAX_JOBS_LISTED: usize = 30;
/// Steps a workflow note lists for one job before it counts the rest.
pub(crate) const MAX_STEPS_LISTED: usize = 20;
/// Names a note lists in one line, or lines of one kind, before it counts
/// the rest: events, filter values, inputs, secrets, environment variables,
/// `needs`, targets, matrix entries and local actions.
pub(crate) const MAX_NAMES_LISTED: usize = 20;
/// Workflow files the guide from push to release cites as sources.
const MAX_GUIDE_WORKFLOWS: usize = 10;

/// The most bytes of a working folder a note follows; a longer one is no
/// folder (the step is read as at the root).
const MAX_DIR_BYTES: usize = 1_024;
/// The most command lines read from one step; what follows is not looked at.
const MAX_STEP_COMMANDS: usize = 2_000;

/// Words that start a line of shell that runs nothing a note names.
const CONTROL_WORDS: [&str; 15] = [
    "then", "fi", "for", "do", "done", "set", "echo", "else", "esac", "case", "exit", "[", "[[",
    "test", "}",
];

/// Words that stand before the command of a statement, with the space that
/// follows them: `if ! cargo fmt --check`, `while cargo test`.
const STATEMENT_WORDS: [&str; 8] = [
    "then ", "do ", "else ", "if ", "elif ", "while ", "until ", "! ",
];

/// A workflow file with what the rest of the repository says about it.
#[derive(Debug)]
pub(crate) struct WorkflowItem<'a> {
    pub path: &'a str,
    pub workflow: &'a Workflow,
    /// Id of its note, `workflow:<path>`.
    pub id: String,
    /// Title of its note, before the registry settles a clash.
    pub title: String,
    /// The action files of the local actions its steps use, in path order.
    pub actions: Vec<String>,
    /// The paths of the workflows its jobs call, in order of the jobs.
    pub called: Vec<String>,
}

impl WorkflowItem<'_> {
    pub fn file_name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(self.path)
    }

    /// The events that start it, each once, in the order of the file.
    pub fn events(&self) -> Vec<&str> {
        let mut events: Vec<&str> = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        for trigger in &self.workflow.triggers {
            if seen.insert(trigger.event.as_str()) {
                events.push(&trigger.event);
            }
        }
        events
    }
}

/// What a command line points at.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Target {
    /// Index in [`Units::list`].
    Unit(usize),
    /// A file of the repository.
    File(String),
}

/// One command of a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CommandLine {
    pub text: String,
    pub label: Option<Label>,
    /// The folder an earlier `cd` of the step moved to.
    pub cwd: Option<Arc<str>>,
}

/// The steps of a job, read.
#[derive(Debug, Default)]
pub(crate) struct JobFacts {
    /// The commands of each step, in the order of the steps.
    pub steps: Vec<Vec<CommandLine>>,
    /// The distinct labels of all steps, in step order.
    pub labels: Vec<Label>,
    /// The units and files the commands point at, each once.
    pub targets: Vec<Target>,
}

#[derive(Debug)]
pub(crate) struct WorkflowView<'a> {
    pub workflows: Vec<WorkflowItem<'a>>,
    /// The local actions no workflow uses, by path.
    pub unused_actions: Vec<String>,
    /// `.github/dependabot.yml` or `.yaml`.
    pub dependabot: Option<String>,
    files: HashSet<&'a str>,
}

impl<'a> WorkflowView<'a> {
    pub fn new(facts: &'a RepoFacts) -> Self {
        let files: HashSet<&str> = facts.files.iter().map(|f| f.path.as_str()).collect();
        let mut sorted: Vec<&_> = facts.workflows.iter().collect();
        sorted.sort_by(|a, b| a.path.cmp(&b.path));
        let paths: HashSet<&str> = sorted.iter().map(|w| w.path.as_str()).collect();
        let mut used: HashSet<String> = HashSet::new();
        let mut workflows = Vec::new();
        for file in sorted {
            let mut actions: BTreeSet<String> = BTreeSet::new();
            let mut called: Vec<String> = Vec::new();
            let mut called_seen: HashSet<String> = HashSet::new();
            for job in &file.workflow.jobs {
                if let Some(path) = job.uses.as_deref().and_then(local_path)
                    && paths.contains(path.as_str())
                    && called_seen.insert(path.clone())
                {
                    called.push(path);
                }
                for step in &job.steps {
                    if let Some(action) = step
                        .uses
                        .as_deref()
                        .and_then(local_path)
                        .and_then(|dir| action_file(&files, &dir))
                    {
                        actions.insert(action);
                    }
                }
            }
            used.extend(actions.iter().cloned());
            let name = file.path.rsplit('/').next().unwrap_or(&file.path);
            workflows.push(WorkflowItem {
                path: &file.path,
                workflow: &file.workflow,
                id: format!("workflow:{}", file.path),
                title: format!("CI Workflow ({})", title_name(name)),
                actions: actions.into_iter().collect(),
                called,
            });
        }
        let mut unused_actions: Vec<String> = files
            .iter()
            .filter(|p| {
                p.starts_with(".github/actions/")
                    && matches!(p.rsplit('/').next(), Some("action.yml" | "action.yaml"))
                    && !used.contains(**p)
            })
            .map(|p| p.to_string())
            .collect();
        unused_actions.sort();
        let dependabot = [".github/dependabot.yml", ".github/dependabot.yaml"]
            .into_iter()
            .find(|p| files.contains(p))
            .map(str::to_string);
        Self {
            workflows,
            unused_actions,
            dependabot,
            files,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.workflows.is_empty()
    }

    pub fn by_path(&self, path: &str) -> Option<&WorkflowItem<'a>> {
        self.workflows.iter().find(|w| w.path == path)
    }

    /// The workflow of the repository that a job's `uses:` calls.
    pub fn called(&self, uses: &str) -> Option<&WorkflowItem<'a>> {
        self.by_path(&local_path(uses)?)
    }

    /// The sources of the guide from push to release: the Dependabot
    /// configuration, the actions no workflow uses (at most
    /// [`MAX_NAMES_LISTED`]), then the workflow files with the most jobs, at
    /// most [`MAX_GUIDE_WORKFLOWS`].
    pub fn guide_sources(&self) -> Vec<String> {
        let mut sources: Vec<String> = self.dependabot.iter().cloned().collect();
        sources.extend(self.unused_actions.iter().take(MAX_NAMES_LISTED).cloned());
        let mut ranked: Vec<&WorkflowItem> = self.workflows.iter().collect();
        ranked.sort_by(|a, b| {
            b.workflow
                .jobs
                .len()
                .cmp(&a.workflow.jobs.len())
                .then(a.path.cmp(b.path))
        });
        sources.extend(
            ranked
                .into_iter()
                .take(MAX_GUIDE_WORKFLOWS)
                .map(|w| w.path.to_string()),
        );
        sources
    }

    /// The commands, labels and targets of the steps of `job` of `workflow`.
    /// A step starts in its own working directory, else its job's, else the
    /// workflow's, else the root of the repository.
    pub fn job_facts(&self, workflow: &Workflow, job: &Job, units: &Units) -> JobFacts {
        let mut facts = JobFacts::default();
        let mut seen: HashSet<Target> = HashSet::new();
        let default_dir = job
            .working_directory
            .as_ref()
            .or(workflow.working_directory.as_ref());
        for step in &job.steps {
            // A folder the runner decides (an expression) is no folder here.
            let start = step
                .working_directory
                .as_ref()
                .or(default_dir)
                .and_then(|dir| join_dir(None, dir));
            let lines = step
                .run
                .as_deref()
                .map(|script| command_lines_from(script, start))
                .unwrap_or_default();
            for line in &lines {
                if let Some(label) = line.label
                    && !facts.labels.contains(&label)
                {
                    facts.labels.push(label);
                }
                for target in self.targets(line, units) {
                    if seen.insert(target.clone()) {
                        facts.targets.push(target);
                    }
                }
            }
            facts.steps.push(lines);
        }
        facts
    }

    /// The units and files a command line points at.
    pub fn targets(&self, line: &CommandLine, units: &Units) -> Vec<Target> {
        let words = words_of(&line.text);
        let mut targets: Vec<Target> = Vec::new();
        let mut seen: HashSet<Target> = HashSet::new();
        let mut push = |target: Target| {
            if seen.insert(target.clone()) {
                targets.push(target);
            }
        };
        let keys = unit_keys(&words);
        let mut explicit = keys
            .iter()
            .filter_map(|key| unit_named(units, key))
            .peekable();
        if explicit.peek().is_some() {
            explicit.for_each(|unit| push(Target::Unit(unit)));
        } else if let Some(unit) = line.cwd.as_deref().and_then(|cwd| unit_at_dir(units, cwd)) {
            push(Target::Unit(unit));
        }
        for word in &words {
            let word = match word.strip_prefix('-') {
                Some(_) => match word.split_once('=') {
                    Some((_, value)) => value,
                    None => continue,
                },
                None => word.as_str(),
            };
            let word = word.replace('\\', "/");
            let word = word.strip_prefix("./").unwrap_or(&word);
            // Relative to the folder of a `cd`, with `.` and `..` resolved.
            let under = line
                .cwd
                .as_deref()
                .and_then(|cwd| join_dir(Some(cwd), word));
            if self.files.contains(word) {
                push(Target::File(word.to_string()));
            } else if let Some(path) = under.filter(|p| self.files.contains(p.as_str())) {
                push(Target::File(path));
            }
        }
        targets
    }
}

/// Characters of a file name that the title of a note does not keep: they
/// open a comment, a formula, a table or emphasis in the notes' Markdown.
const TITLE_MARKS: &str = "%$~=*_[]#|^<>";
/// The most bytes of a file name a title keeps, so that the file name of
/// the note stays under the limit of a file system.
const MAX_TITLE_NAME_BYTES: usize = 100;

/// Whether `c` draws nothing or changes the direction of the text around it.
pub(crate) fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}'
        | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}' | '\u{fe00}'..='\u{fe0f}'
        | '\u{e0100}'..='\u{e01ef}' | '\u{180e}' | '\u{34f}' | '\u{115f}' | '\u{1160}'
        | '\u{3164}' | '\u{ffa0}')
}

/// The file name of a workflow as its note's title holds it: a backtick is
/// an apostrophe, marks and invisible characters are spaces, runs of spaces
/// are one, and a name over [`MAX_TITLE_NAME_BYTES`] is cut. Two names may
/// give one title; the vault tells their notes apart.
fn title_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c == '`' {
                '\''
            } else if c.is_control() || is_invisible(c) || TITLE_MARKS.contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    let flat = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return "workflow".into();
    }
    if flat.len() <= MAX_TITLE_NAME_BYTES {
        return flat;
    }
    let mut end = MAX_TITLE_NAME_BYTES;
    while !flat.is_char_boundary(end) {
        end -= 1;
    }
    let mut cut = flat[..end].to_string();
    cut.push('…');
    cut
}

/// The repository-relative path a `uses:` names when it starts with `./`.
fn local_path(uses: &str) -> Option<String> {
    let rest = uses.trim().strip_prefix("./")?;
    if rest.contains("${{") {
        return None;
    }
    Some(rest.trim_end_matches('/').to_string())
}

/// The action file of the local action in `dir`, when the repository has one.
fn action_file(files: &HashSet<&str>, dir: &str) -> Option<String> {
    ["action.yml", "action.yaml"].into_iter().find_map(|name| {
        let path = if dir.is_empty() {
            name.to_string()
        } else {
            format!("{dir}/{name}")
        };
        files.contains(path.as_str()).then_some(path)
    })
}

/// The command lines of a step: its script split into commands, each with
/// the label of its line.
pub(crate) fn step_lines(step: &Step) -> Vec<CommandLine> {
    step.run.as_deref().map(command_lines).unwrap_or_default()
}

/// The commands of a script. It is split on line breaks, `&&`, `||` and
/// `;`, and of a pipe only the first command is kept. A line that ends in
/// `\` or a backtick goes on in the next one. Comments, blank lines and the
/// shell's control words are left out; a `cd` runs no command of its own,
/// but the folder it moves to is that of the lines after it.
fn command_lines(script: &str) -> Vec<CommandLine> {
    command_lines_from(script, None)
}

/// The commands of a script that starts in the folder `start`.
fn command_lines_from(script: &str, start: Option<String>) -> Vec<CommandLine> {
    let mut logical: Vec<String> = Vec::new();
    let mut pending = String::new();
    for raw in script.split('\n') {
        let line = raw.trim_end_matches('\r').trim_end();
        // A backtick that ends a line goes on only when it is not the
        // close of a command substitution.
        let (body, goes_on) = match line.strip_suffix(['\\', '`']) {
            Some(body) if !line.ends_with('`') || line.matches('`').count() % 2 == 1 => {
                (body, true)
            }
            _ => (line, false),
        };
        let body = body.trim();
        if !body.is_empty() {
            if !pending.is_empty() {
                pending.push(' ');
            }
            pending.push_str(body);
        }
        if !goes_on {
            logical.push(std::mem::take(&mut pending));
        }
    }
    logical.push(pending);
    let mut lines: Vec<CommandLine> = Vec::new();
    let mut cwd: Option<Arc<str>> = start.map(Arc::from);
    // The delimiter of a here-document whose body the lines are in.
    let mut here: Option<String> = None;
    // The folder outside each open group in parentheses.
    let mut subshells: Vec<Option<Arc<str>>> = Vec::new();
    // How many `case` statements the lines are in.
    let mut cases = 0usize;
    // The `$(` of the step that no `)` has closed yet.
    let mut substitutions = 0usize;
    'script: for line in logical {
        // The lines are trimmed already, so `<<-` needs no case of its own.
        let line = line.trim();
        if let Some(delimiter) = &here {
            if line == delimiter {
                here = None;
            }
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        here = here_document(line);
        for segment in split_commands(line) {
            let (mut text, opens, closes) = group_inner(&segment, &mut substitutions, cases > 0);
            // A group in parentheses runs in a shell of its own: the folder
            // of the shell outside it comes back at its end.
            if opens {
                subshells.push(cwd.clone());
            }
            while let Some(rest) = STATEMENT_WORDS
                .iter()
                .find_map(|word| text.strip_prefix(word))
            {
                text = rest.trim_start();
            }
            let first = text.split_whitespace().next().unwrap_or("");
            match first {
                "case" => cases += 1,
                "esac" => cases = cases.saturating_sub(1),
                _ => {}
            }
            if first.is_empty() || CONTROL_WORDS.contains(&first) {
                // Nothing to run, but the group may end here.
            } else if first == "cd" {
                cwd = words_of(text)
                    .get(1)
                    .and_then(|dir| join_dir(cwd.as_deref(), dir))
                    .map(Arc::from);
            } else {
                lines.push(CommandLine {
                    text: text.to_string(),
                    label: label_of_line(text),
                    cwd: cwd.clone(),
                });
                if lines.len() >= MAX_STEP_COMMANDS {
                    break 'script;
                }
            }
            if closes && let Some(outside) = subshells.pop() {
                cwd = outside;
            }
        }
    }
    lines
}

/// The delimiter of the here-document a line opens (`<<EOF`, `<<-EOF`,
/// `<<'EOF'`). It starts at a `<<` outside quotes and outside `$(( … ))`
/// whose delimiter starts with a letter, an underscore, a quote or a
/// backslash; a here-string (`<<<`) starts none.
fn here_document(line: &str) -> Option<String> {
    let mut quote: Option<char> = None;
    let mut arithmetic = 0usize;
    let mut i = 0;
    while i < line.len() {
        let rest = &line[i..];
        let c = rest.chars().next()?;
        let step = c.len_utf8();
        if let Some(q) = quote {
            if c == '\\' && q == '"' {
                i += step + rest[step..].chars().next().map_or(0, char::len_utf8);
                continue;
            }
            if c == q {
                quote = None;
            }
        } else if matches!(c, '"' | '\'') {
            quote = Some(c);
        } else if c == '#'
            && line[..i]
                .chars()
                .next_back()
                .is_none_or(char::is_whitespace)
        {
            // An unquoted ` #` starts a comment: nothing after it runs.
            return None;
        } else if rest.starts_with("$((")
            || (rest.starts_with("((")
                && line[..i]
                    .chars()
                    .next_back()
                    .is_none_or(|p| p.is_whitespace() || matches!(p, ';' | '&' | '|')))
        {
            // `$(( … ))`, and `(( … ))` at the start of a command.
            arithmetic += 1;
            i += if c == '$' { 3 } else { 2 };
            continue;
        } else if arithmetic > 0 && rest.starts_with("))") {
            arithmetic -= 1;
            i += 2;
            continue;
        } else if arithmetic == 0 && rest.starts_with("<<") {
            let after = rest.trim_start_matches('<');
            if rest.len() - after.len() > 2 {
                // A here-string: skip all its angle brackets.
                i += rest.len() - after.len();
                continue;
            }
            let word = after.strip_prefix('-').unwrap_or(after).trim_start();
            if word.starts_with(|c: char| c.is_alphabetic() || matches!(c, '_' | '\'' | '"' | '\\'))
            {
                // The word runs to a blank or one of `;&|<>)`; its quotes
                // and backslashes only quote it.
                let delimiter: String = word
                    .chars()
                    .take_while(|c| {
                        !c.is_whitespace() && !matches!(c, ';' | '&' | '|' | '<' | '>' | ')')
                    })
                    .filter(|c| !matches!(c, '\'' | '"' | '\\'))
                    .collect();
                if !delimiter.is_empty() {
                    return Some(delimiter);
                }
            }
            i += 2;
            continue;
        }
        i += step;
    }
    None
}

/// A command inside a group: the text without the `(` or `{ ` that opens
/// the group and the `)` or `}` that closes it, when it has no pair of its
/// own (`$(date)` and `${HOME}` keep theirs). The flags tell whether the
/// segment opened and whether it closed a group in parentheses.
///
/// The `)` that closes a group is the first one outside quotes that no `(`
/// of the segment and no `$(` of an earlier segment of the line
/// (`substitutions`) pairs; what follows it (a redirection) is dropped. In a
/// `case` (`in_case`) a word before a `)` that follows `in`, a `|` or the
/// start of the segment is a pattern, which closes nothing.
fn group_inner<'a>(
    segment: &'a str,
    substitutions: &mut usize,
    in_case: bool,
) -> (&'a str, bool, bool) {
    let mut text = segment.trim();
    let mut opens = false;
    let mut closes = false;
    if let Some(rest) = text.strip_prefix('(') {
        text = rest.trim_start();
        opens = true;
    } else if let Some(rest) = text.strip_prefix("{ ") {
        text = rest.trim_start();
    }
    let in_case = in_case || text.starts_with("case ");
    let mut quote: Option<char> = None;
    let mut depth = 0usize;
    // The word being read, and the one before it, as byte ranges.
    let mut word: Option<usize> = None;
    let mut before_word: Option<(usize, usize)> = None;
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        if let Some(q) = quote {
            if c == '\\' && q == '"' {
                chars.next();
            } else if c == q {
                quote = None;
            }
            continue;
        }
        if c.is_whitespace() {
            if let Some(start) = word.take() {
                before_word = Some((start, at));
            }
            continue;
        }
        let directly = word.is_some();
        let started = *word.get_or_insert(at);
        match c {
            '\\' => {
                chars.next();
            }
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ')' if *substitutions > 0 => *substitutions -= 1,
            ')' => {
                let before = text[..at].trim();
                // A pattern is one word right before the `)`, after `in`, a
                // `|` or the start of the segment.
                let pattern = in_case
                    && directly
                    && &text[started..at] != "esac"
                    && before_word.is_none_or(|(s, e)| matches!(&text[s..e], "in" | "|"));
                if pattern {
                    before_word = Some((started, at));
                    word = None;
                    continue;
                }
                text = before;
                closes = true;
                break;
            }
            _ => {}
        }
    }
    if !closes {
        *substitutions += depth;
    }
    if text.ends_with('}') && text.matches('}').count() > text.matches('{').count() {
        text = text[..text.len() - 1].trim_end();
    }
    (text, opens, closes)
}

/// The commands of one line of shell. A quoted part and a `${{ … }}`
/// expression hold no separator; an unquoted ` #` starts a comment.
fn split_commands(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut kept: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut expression = false;
    // The command that follows a `|` is not the first of its pipe.
    let mut after_pipe = false;
    let mut i = 0;
    let end = |current: &mut String, after_pipe: bool, kept: &mut Vec<String>| {
        let text = current.trim();
        if !after_pipe && !text.is_empty() {
            kept.push(text.to_string());
        }
        current.clear();
    };
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if expression {
            current.push(c);
            if c == '}' && next == Some('}') {
                current.push('}');
                i += 1;
                expression = false;
            }
        } else if let Some(q) = quote {
            current.push(c);
            if c == '\\' && q == '"' {
                if let Some(n) = next {
                    current.push(n);
                    i += 1;
                }
            } else if c == q {
                quote = None;
            }
        } else if c == '$' && next == Some('{') && chars.get(i + 2) == Some(&'{') {
            current.push_str("${{");
            expression = true;
            i += 2;
        } else if matches!(c, '"' | '\'') {
            quote = Some(c);
            current.push(c);
        } else if c == '#' && current.chars().next_back().is_none_or(char::is_whitespace) {
            break;
        } else if (c == '&' && next == Some('&')) || (c == '|' && next == Some('|')) {
            end(&mut current, after_pipe, &mut kept);
            after_pipe = false;
            i += 1;
        } else if c == ';' {
            end(&mut current, after_pipe, &mut kept);
            after_pipe = false;
        } else if c == '|' {
            end(&mut current, after_pipe, &mut kept);
            after_pipe = true;
        } else {
            current.push(c);
        }
        i += 1;
    }
    end(&mut current, after_pipe, &mut kept);
    kept
}

/// The folder `dir` names when a script stands in `cwd`; `None` when it
/// leaves the repository or names a folder only the runner knows.
fn join_dir(cwd: Option<&str>, dir: &str) -> Option<String> {
    if dir.len() > MAX_DIR_BYTES {
        return None;
    }
    let dir = dir.replace('\\', "/");
    if dir.starts_with(['/', '~', '$', '-']) || dir.contains("${{") || dir.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = cwd.map(|c| c.split('/').collect()).unwrap_or_default();
    for part in dir.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    let joined = parts.join("/");
    (!parts.is_empty() && joined.len() <= MAX_DIR_BYTES).then_some(joined)
}

/// What a command line names as a unit: the values of the flags that pick a
/// package, a workspace or a folder.
fn unit_keys(words: &[String]) -> Vec<String> {
    let Some((program, rest)) = without_prefixes(words).split_first() else {
        return Vec::new();
    };
    let flags: &[&str] = match program.as_str() {
        "cargo" => &["-p", "--package"],
        "npm" => &["-w", "--workspace"],
        "pnpm" => &["--filter", "-F"],
        "go" => &["-C"],
        "mvn" => &["-pl", "--projects"],
        "gradle" | "./gradlew" | "gradlew" => &["-p", "--project-dir"],
        _ => &[],
    };
    let mut keys: Vec<String> = Vec::new();
    let mut take = |value: &str| {
        for key in value.split(',') {
            keys.push(key.to_string());
        }
    };
    let mut i = 0;
    while i < rest.len() {
        let word = rest[i].as_str();
        if flags.contains(&word) {
            if let Some(value) = rest.get(i + 1) {
                take(value);
            }
            i += 1;
        } else if let Some((flag, value)) = word.split_once('=')
            && flags.contains(&flag)
        {
            take(value);
        } else if word == "--manifest-path" && program == "cargo" {
            if let Some(value) = rest.get(i + 1) {
                take(value.strip_suffix("Cargo.toml").unwrap_or(value));
            }
            i += 1;
        } else if let Some(value) = word.strip_prefix("--manifest-path=")
            && program == "cargo"
        {
            take(value.strip_suffix("Cargo.toml").unwrap_or(value));
        } else if program == "yarn" && word == "workspace" {
            if let Some(value) = rest.get(i + 1) {
                take(value);
            }
            i += 1;
        }
        i += 1;
    }
    keys
}

/// The unit of the folder `dir`: the one whose directory it is, else the one
/// whose directory holds it, the deepest. The unit at the repository root
/// holds every folder and so says nothing.
fn unit_at_dir(units: &Units, dir: &str) -> Option<usize> {
    let list = &units.list;
    list.iter().position(|u| u.dir == dir).or_else(|| {
        list.iter()
            .enumerate()
            .filter(|(_, u)| !u.dir.is_empty() && dir.starts_with(&format!("{}/", u.dir)))
            .max_by_key(|(_, u)| u.dir.len())
            .map(|(at, _)| at)
    })
}

/// The unit a name stands for: the one with that package, else that name,
/// else that directory.
fn unit_named(units: &Units, key: &str) -> Option<usize> {
    let key = key.replace('\\', "/");
    let key = key.trim().trim_start_matches("...").trim_start_matches(':');
    let key = key.strip_prefix("./").unwrap_or(key).trim_end_matches('/');
    if key.is_empty() || key == "." {
        return None;
    }
    let list = &units.list;
    list.iter()
        .position(|u| u.package == key)
        .or_else(|| list.iter().position(|u| u.name == key))
        .or_else(|| list.iter().position(|u| u.dir == key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Repo;

    fn lines(script: &str) -> Vec<(String, Option<Label>)> {
        command_lines(script)
            .into_iter()
            .map(|c| (c.text, c.label))
            .collect()
    }

    fn expect(script: &str, want: &[(&str, Option<Label>)]) {
        let want: Vec<(String, Option<Label>)> =
            want.iter().map(|(t, l)| (t.to_string(), *l)).collect();
        assert_eq!(lines(script), want, "{script:?}");
    }

    #[test]
    fn a_script_is_split_into_its_commands() {
        expect(
            "cargo build && cargo test || echo failed; cargo fmt --all\n",
            &[
                ("cargo build", Some(Label::Build)),
                ("cargo test", Some(Label::Test)),
                ("cargo fmt --all", Some(Label::Format)),
            ],
        );
        expect(
            "cargo test 2>&1 | tee test.log | grep ok && cargo clippy\n",
            &[
                ("cargo test 2>&1", Some(Label::Test)),
                ("cargo clippy", Some(Label::Lint)),
            ],
        );
        expect(
            "# a comment\n\n   \ncargo \\\n  test \\\n  --workspace\nset -e\necho hi\n",
            &[("cargo test --workspace", Some(Label::Test))],
        );
        expect(
            "if [ -f x ]; then\n  npm test\nfi\nfor f in a b; do\n  ./run.sh $f\ndone\n",
            &[("npm test", Some(Label::Test)), ("./run.sh $f", None)],
        );
        expect(
            "cargo test # run it\r\ncargo fmt\r\n",
            &[
                ("cargo test", Some(Label::Test)),
                ("cargo fmt", Some(Label::Format)),
            ],
        );
        // A line ending in a backtick goes on, as in PowerShell.
        expect(
            "cargo build `\n  --release\n",
            &[("cargo build --release", Some(Label::Build))],
        );
    }

    #[test]
    fn a_title_keeps_nothing_that_marks_text_up() {
        assert_eq!(title_name("ci.yml"), "ci.yml");
        assert_eq!(title_name("a`b.yml"), "a'b.yml");
        assert_eq!(
            title_name("x%%y $x$ ~z~ =a= *b* _c_.yml"),
            "x y x z a b c .yml"
        );
        assert_eq!(title_name("a[b]#c|d^e<f>.yml"), "a b c d e f .yml");
        assert_eq!(
            title_name("a\u{202e}b\u{200b}c\u{feff}d\te\n.yml"),
            "a b c d e .yml"
        );
        assert_eq!(title_name("%$"), "workflow");
        assert_eq!(title_name(""), "workflow");
        let long = format!("{}.yml", "é".repeat(300));
        let cut = title_name(&long);
        assert_eq!(cut.len(), MAX_TITLE_NAME_BYTES + '…'.len_utf8());
        assert!(cut.ends_with('…') && cut.starts_with("éé"));
        let cjk = format!("{}.yml", "日".repeat(80));
        let cut = title_name(&cjk);
        assert_eq!(cut.len(), 99 + '…'.len_utf8());
        assert!(cut.ends_with('…') && cut.starts_with("日日"));
        let mixed = format!("{}{}.yml", "日".repeat(70), "a".repeat(30));
        let cut = title_name(&mixed);
        assert_eq!(cut.len(), 99 + '…'.len_utf8());
        assert!(cut.ends_with("日…"), "{cut}");
        let ascii = format!("{}.yml", "a".repeat(96));
        assert_eq!(title_name(&ascii), ascii);
        assert!(is_invisible('\u{ad}') && is_invisible('\u{2069}') && !is_invisible('a'));
        for c in [
            '\u{e0000}',
            '\u{e0001}',
            '\u{e007f}',
            '\u{fe00}',
            '\u{fe0f}',
            '\u{e0100}',
            '\u{e01ef}',
            '\u{180e}',
            '\u{34f}',
            '\u{115f}',
            '\u{1160}',
            '\u{3164}',
            '\u{ffa0}',
        ] {
            assert!(is_invisible(c), "{c:?}");
            assert_eq!(title_name(&format!("a{c}b.yml")), "a b.yml", "{c:?}");
        }
        assert!(
            !is_invisible('\u{e0080}') && !is_invisible('\u{fe10}') && !is_invisible('\u{e01f0}')
        );
    }

    #[test]
    fn a_folder_over_the_cap_names_no_unit_and_a_long_one_costs_little() {
        assert_eq!(MAX_DIR_BYTES, 1_024);
        assert!(join_dir(None, &"a".repeat(1_024)).is_some());
        assert_eq!(join_dir(None, &"a".repeat(1_025)), None);
        let base = join_dir(None, &"a".repeat(1_000)).unwrap();
        assert_eq!(join_dir(Some(&base), &"b".repeat(24)), None);
        assert!(join_dir(Some(&base), &"b".repeat(23)).is_some());
        let huge = "a/".repeat(50_000);
        let script = "x;".repeat(50_000);
        let started = std::time::Instant::now();
        let found = command_lines_from(&script, join_dir(None, &huge));
        assert_eq!(found.len(), MAX_STEP_COMMANDS);
        assert!(found.iter().all(|c| c.cwd.is_none()));
        let cd = format!("cd {huge}\n{script}");
        assert_eq!(command_lines(&cd).len(), MAX_STEP_COMMANDS);
        assert!(started.elapsed().as_secs() < 5);
    }

    #[test]
    fn a_group_in_parentheses_ends_the_folder_a_cd_in_it_moved_to() {
        let found = command_lines("(cd web && npm ci)\ncargo test\n");
        let cwd: Vec<Option<&str>> = found.iter().map(|c| c.cwd.as_deref()).collect();
        assert_eq!(cwd, [Some("web"), None]);
        let found = command_lines("cd api\n(cd ../web && npm ci)\nmake\n");
        let cwd: Vec<Option<&str>> = found.iter().map(|c| c.cwd.as_deref()).collect();
        assert_eq!(cwd, [Some("web"), Some("api")]);
        // A group of braces runs in the shell itself and keeps the folder.
        let found = command_lines("{ cd web; npm ci; }\ncargo test\n");
        let cwd: Vec<Option<&str>> = found.iter().map(|c| c.cwd.as_deref()).collect();
        assert_eq!(cwd, [Some("web"), Some("web")]);
        let found = command_lines("(cd web)\ncargo test\n");
        assert_eq!(found[0].cwd, None);
    }

    #[test]
    fn a_group_ends_at_its_own_close_whatever_follows_it() {
        let cwds = |script: &str| -> Vec<Option<String>> {
            command_lines(script)
                .iter()
                .map(|c| c.cwd.as_deref().map(str::to_string))
                .collect()
        };
        let some = |s: &str| Some(s.to_string());
        // A redirection after the `)` does not keep the group open.
        assert_eq!(
            cwds("(cd web && npm ci) > log\ncargo test\n"),
            [some("web"), None]
        );
        assert_eq!(
            cwds("(cd docs && make) 2>&1 | tee x\ncargo test\n"),
            [some("docs"), None]
        );
        // The `)` of a `$(` inside an open group closes no group.
        assert_eq!(
            cwds("(\ncd web\nx=$(cd a && pwd)\nnpm ci\n)\ncargo test\n"),
            [some("web"), some("web"), some("web"), None]
        );
        // Nor does the `)` that ends a pattern of a `case`.
        assert_eq!(
            cwds("(\ncd web\ncase $x in\n  a) npm ci ;;\n  b|c) make ;;\nesac\n)\ncargo test\n"),
            [some("web"), some("web"), None]
        );
        assert_eq!(
            cwds("(cd web; case $x in a) npm ci;; esac)\ncargo test\n"),
            [None]
        );
        // A pattern in a one-line `case` ends at its `)`; the group goes on.
        assert_eq!(
            cwds("(cd web; case $x in a) npm ci;; esac; make)\ncargo test\n"),
            [some("web"), None]
        );
        // A `$(` that spans lines keeps its `)` from closing the group.
        assert_eq!(
            cwds("(\ncd web\nx=$(\npwd\n)\nnpm ci\n)\ncargo test\n"),
            [some("web"), some("web"), some("web"), some("web"), None]
        );
    }

    #[test]
    fn a_long_run_of_closing_parentheses_in_a_case_is_read_in_one_pass() {
        // Checks the time: a scan that reread the segment for each `)` would
        // take seconds on this input.
        let script = format!("case x in\na{}\ncargo test\n", ")".repeat(200_000));
        let started = std::time::Instant::now();
        let found = command_lines(&script);
        assert!(found.iter().any(|c| c.text == "cargo test"));
        let spaced = format!("case x in\n{}\n", "a) ".repeat(70_000));
        assert!(command_lines(&spaced).len() <= MAX_STEP_COMMANDS);
        assert!(started.elapsed().as_secs() < 3);
    }

    #[test]
    fn a_here_document_ignores_a_comment_and_arithmetic_and_ends_at_a_delimiter_mark() {
        expect(
            "make # see <<EOF\ncargo test\n",
            &[("make", None), ("cargo test", Some(Label::Test))],
        );
        let found = lines("(( a<<b ))\ncargo test\n");
        assert_eq!(found.last().unwrap().0, "cargo test");
        expect(
            "cat <<EOF-1\ncargo test\nEOF-1\ncargo fmt\n",
            &[("cat <<EOF-1", None), ("cargo fmt", Some(Label::Format))],
        );
        expect(
            "cat <<EOF>out\ncargo test\nEOF\ncargo fmt\n",
            &[("cat <<EOF>out", None), ("cargo fmt", Some(Label::Format))],
        );
        expect(
            "(cat <<'EOF')\ncargo test\nEOF\ncargo fmt\n",
            &[("cat <<'EOF'", None), ("cargo fmt", Some(Label::Format))],
        );
    }

    #[test]
    fn a_here_document_starts_only_at_a_real_redirection() {
        // Arithmetic and quoted text hold no here-document.
        expect(
            "echo $((1<<2))\ncargo test\n",
            &[("cargo test", Some(Label::Test))],
        );
        expect(
            "echo \"a << b\"\ncargo test\n",
            &[("cargo test", Some(Label::Test))],
        );
        expect(
            "echo 'x <<EOF'\ncargo test\n",
            &[("cargo test", Some(Label::Test))],
        );
        expect(
            "let x=1<<2\ncargo test\n",
            &[("let x=1<<2", None), ("cargo test", Some(Label::Test))],
        );
        // A here-string opens none.
        expect(
            "cat <<<EOF\ncargo test\n",
            &[("cat <<<EOF", None), ("cargo test", Some(Label::Test))],
        );
        // A delimiter may start with a letter, an underscore or a quote.
        expect(
            "cat <<_END\ncargo test\n_END\ncargo fmt\n",
            &[("cat <<_END", None), ("cargo fmt", Some(Label::Format))],
        );
        expect(
            "cat << \"EOF\"\ncargo test\nEOF\ncargo fmt\n",
            &[("cat << \"EOF\"", None), ("cargo fmt", Some(Label::Format))],
        );
        // A real one after an arithmetic expression on the same line.
        expect(
            "echo $((1<<2)); cat <<EOF\ncargo test\nEOF\ncargo fmt\n",
            &[("cat <<EOF", None), ("cargo fmt", Some(Label::Format))],
        );
    }

    #[test]
    fn a_prefix_a_group_and_a_here_document_do_not_hide_or_add_commands() {
        expect(
            "if ! cargo fmt --check; then\n  exit 1\nfi\nwhile cargo test; do sleep 1; done\nif [ -f x ]; then npm test; fi\nuntil ! cargo build; do sleep 2; done\n",
            &[
                ("cargo fmt --check", Some(Label::Format)),
                ("cargo test", Some(Label::Test)),
                ("sleep 1", None),
                ("npm test", Some(Label::Test)),
                ("cargo build", Some(Label::Build)),
                ("sleep 2", None),
            ],
        );
        expect(
            "RUST_BACKTRACE=1 cargo test -p a\nCI=true npm test\nxvfb-run -a npm test\n",
            &[
                ("RUST_BACKTRACE=1 cargo test -p a", Some(Label::Test)),
                ("CI=true npm test", Some(Label::Test)),
                ("xvfb-run -a npm test", Some(Label::Test)),
            ],
        );
        expect(
            "(cd web && npm test)\n{ cargo fmt; cargo clippy; }\necho $(date) ${HOME}\n",
            &[
                ("npm test", Some(Label::Test)),
                ("cargo fmt", Some(Label::Format)),
                ("cargo clippy", Some(Label::Lint)),
            ],
        );
        expect(
            "cat <<EOF > a.txt\ncargo test\nEOF\ncat <<-'END'\n\tcargo build\n\tEND\ncat <<< cargo\ncargo fmt\n",
            &[
                ("cat <<EOF > a.txt", None),
                ("cat <<-'END'", None),
                ("cat <<< cargo", None),
                ("cargo fmt", Some(Label::Format)),
            ],
        );
    }

    #[test]
    fn a_quote_and_an_expression_hold_no_separator() {
        expect(
            "echo x\nmake \"a && b\" && npm test\n",
            &[("make \"a && b\"", None), ("npm test", Some(Label::Test))],
        );
        expect(
            "if [ \"${{ a && b || c }}\" = x ]; then cargo test; fi\n",
            &[("cargo test", Some(Label::Test))],
        );
        expect(
            "cargo test -- --skip 'a;b' # c && d\n",
            &[("cargo test -- --skip 'a;b'", Some(Label::Test))],
        );
    }

    #[test]
    fn a_cd_moves_the_commands_after_it() {
        let found = command_lines("cd web && npm test\ncd ../api\nmake\ncd /abs\nls\n");
        let cwd: Vec<Option<&str>> = found.iter().map(|c| c.cwd.as_deref()).collect();
        assert_eq!(cwd, [Some("web"), Some("api"), None]);
        let found = command_lines("cd a/b\ncd ..\nmake\n");
        assert_eq!(found[0].cwd.as_deref(), Some("a"));
        assert_eq!(command_lines("cd web\ncd -\nmake\n")[0].cwd, None);
    }

    fn write(root: &std::path::Path, files: &[(&str, &str)]) {
        for (rel, text) in files {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    /// A repository with two crates, a web package and scripts.
    fn fixture() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            &[
                (
                    "Cargo.toml",
                    "[workspace]\nmembers = [\"crates/core\", \"crates/cli\"]\nresolver = \"2\"\n",
                ),
                (
                    "crates/core/Cargo.toml",
                    "[package]\nname = \"shapes-core\"\nversion = \"0.1.0\"\n",
                ),
                ("crates/core/src/lib.rs", "pub fn area() -> u8 { 1 }\n"),
                (
                    "crates/cli/Cargo.toml",
                    "[package]\nname = \"shapes-cli\"\nversion = \"0.1.0\"\n",
                ),
                ("crates/cli/src/main.rs", "fn main() {}\n"),
                (
                    "web/package.json",
                    "{ \"name\": \"@acme/web\", \"scripts\": { \"test\": \"jest\" } }\n",
                ),
                (
                    "web/src/index.ts",
                    "export function a(): number { return 1; }\n",
                ),
                ("scripts/vm/test-release.ps1", "Write-Host hi\n"),
                ("scripts/check.sh", "echo hi\n"),
                (
                    ".github/actions/setup/action.yml",
                    "name: setup\nruns:\n  using: composite\n  steps: []\n",
                ),
                (
                    ".github/actions/spare/action.yaml",
                    "name: spare\nruns:\n  using: composite\n  steps: []\n",
                ),
                (".github/dependabot.yml", "version: 2\nupdates: []\n"),
                (
                    ".github/workflows/ci.yml",
                    "name: CI\non:\n  push:\n    branches: [main]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: ./.github/actions/setup\n      - uses: ./.github/actions/missing\n      - uses: actions/checkout@v4\n      - run: cargo test -p shapes-core\n  deploy:\n    needs: test\n    uses: ./.github/workflows/release.yaml\n",
                ),
                (
                    ".github/workflows/release.yaml",
                    "on: workflow_call\njobs:\n  ship:\n    runs-on: ubuntu-latest\n    steps:\n      - run: pwsh scripts/vm/test-release.ps1\n",
                ),
                (".github/workflows/sub/nested.yml", "on: push\njobs: {}\n"),
            ],
        );
        dir
    }

    #[test]
    fn the_view_finds_actions_called_workflows_and_dependabot() {
        let dir = fixture();
        let facts = cw_parse::scan_repo(dir.path()).unwrap();
        let view = WorkflowView::new(&facts);
        let paths: Vec<&str> = view.workflows.iter().map(|w| w.path).collect();
        assert_eq!(
            paths,
            [".github/workflows/ci.yml", ".github/workflows/release.yaml"]
        );
        let ci = &view.workflows[0];
        assert_eq!(ci.id, "workflow:.github/workflows/ci.yml");
        assert_eq!(ci.title, "CI Workflow (ci.yml)");
        assert_eq!(ci.actions, [".github/actions/setup/action.yml"]);
        assert_eq!(ci.called, [".github/workflows/release.yaml"]);
        assert_eq!(ci.events(), ["push"]);
        assert!(view.workflows[1].actions.is_empty());
        assert!(view.workflows[1].called.is_empty());
        assert_eq!(view.unused_actions, [".github/actions/spare/action.yaml"]);
        assert_eq!(view.dependabot.as_deref(), Some(".github/dependabot.yml"));
        assert_eq!(
            view.guide_sources(),
            [
                ".github/dependabot.yml",
                ".github/actions/spare/action.yaml",
                ".github/workflows/ci.yml",
                ".github/workflows/release.yaml",
            ]
        );
    }

    #[test]
    fn a_working_directory_is_where_the_commands_of_a_step_start() {
        let dir = fixture();
        write(
            dir.path(),
            &[(
                ".github/workflows/dirs.yml",
                "on: push\ndefaults:\n  run:\n    working-directory: web\njobs:\n  top:\n    steps:\n      - run: npm test\n  own:\n    defaults:\n      run:\n        working-directory: crates/core\n    steps:\n      - run: cargo test\n      - run: npm test\n        working-directory: web\n      - run: make\n        working-directory: ${{ github.workspace }}/web\n      - run: cd ../cli && cargo build\n  moved:\n    steps:\n      - run: cd .. && cd crates/cli && make\n        working-directory: web\n",
            )],
        );
        let facts = cw_parse::scan_repo(dir.path()).unwrap();
        let metrics = crate::analyze(&facts);
        let repo = Repo::at(dir.path(), &facts, &metrics);
        let view = WorkflowView::new(&facts);
        let unit = |name: &str| {
            repo.units
                .list
                .iter()
                .position(|u| u.package == name)
                .unwrap()
        };
        let item = view.by_path(".github/workflows/dirs.yml").unwrap();
        let targets = |at: usize| {
            let job = &item.workflow.jobs[at];
            view.job_facts(item.workflow, job, &repo.units)
                .steps
                .iter()
                .map(|lines| {
                    lines
                        .iter()
                        .flat_map(|l| view.targets(l, &repo.units))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        // The workflow's default.
        assert_eq!(targets(0), [vec![Target::Unit(unit("@acme/web"))]]);
        // The job's default, a step's own folder, an expression, a `cd`.
        assert_eq!(
            targets(1),
            [
                vec![Target::Unit(unit("shapes-core"))],
                vec![Target::Unit(unit("@acme/web"))],
                vec![],
                vec![Target::Unit(unit("shapes-cli"))],
            ]
        );
        // A `cd` inside the step moves on from the folder of the step.
        assert_eq!(targets(2), [vec![Target::Unit(unit("shapes-cli"))]]);
    }

    #[test]
    fn a_command_points_at_units_and_files() {
        let dir = fixture();
        let facts = cw_parse::scan_repo(dir.path()).unwrap();
        let metrics = crate::analyze(&facts);
        let repo = Repo::at(dir.path(), &facts, &metrics);
        let view = WorkflowView::new(&facts);
        let unit = |name: &str| {
            repo.units
                .list
                .iter()
                .position(|u| u.package == name)
                .unwrap_or_else(|| panic!("no unit {name}"))
        };
        let targets = |script: &str| -> Vec<Target> {
            let mut all = Vec::new();
            for line in command_lines(script) {
                all.extend(view.targets(&line, &repo.units));
            }
            all
        };
        assert_eq!(
            targets("cargo test -p shapes-core"),
            [Target::Unit(unit("shapes-core"))]
        );
        assert_eq!(
            targets("cargo build --package=shapes-cli"),
            [Target::Unit(unit("shapes-cli"))]
        );
        assert_eq!(
            targets("cargo test --manifest-path crates/core/Cargo.toml"),
            [
                Target::Unit(unit("shapes-core")),
                Target::File("crates/core/Cargo.toml".into())
            ]
        );
        assert_eq!(
            targets("npm -w @acme/web test"),
            [Target::Unit(unit("@acme/web"))]
        );
        assert_eq!(
            targets("cd web && npm test"),
            [Target::Unit(unit("@acme/web"))]
        );
        assert_eq!(targets("cd nowhere && make"), []);
        // A working folder is a directory: the unit that holds it.
        assert_eq!(
            targets("cd crates/core/src && make"),
            [Target::Unit(unit("shapes-core"))]
        );
        assert_eq!(
            targets("cd web && bash ../scripts/check.sh"),
            [
                Target::Unit(unit("@acme/web")),
                Target::File("scripts/check.sh".into())
            ]
        );
        assert_eq!(targets("cd .. && bash ../scripts/check.sh"), []);
        assert_eq!(
            targets("RUST_BACKTRACE=1 cargo test -p shapes-core"),
            [Target::Unit(unit("shapes-core"))]
        );
        assert_eq!(
            targets("env X=1 pnpm -F @acme/web test"),
            [Target::Unit(unit("@acme/web"))]
        );
        assert_eq!(
            targets("sudo cargo build -p shapes-cli"),
            [Target::Unit(unit("shapes-cli"))]
        );
        assert_eq!(
            targets("gradlew -p web build"),
            [Target::Unit(unit("@acme/web"))]
        );
        assert_eq!(
            targets("(cd web && npm test)"),
            [Target::Unit(unit("@acme/web"))]
        );
        assert_eq!(
            targets("pwsh -File .\\scripts\\vm\\test-release.ps1 \"x\""),
            [Target::File("scripts/vm/test-release.ps1".into())]
        );
        assert_eq!(
            targets("cd scripts\n./check.sh"),
            [Target::File("scripts/check.sh".into())]
        );
        assert_eq!(targets("cargo test -p no-such-crate"), []);
        let job = &view.workflows[0].workflow.jobs[0];
        let facts = view.job_facts(view.workflows[0].workflow, job, &repo.units);
        assert_eq!(facts.labels, [Label::Test]);
        assert_eq!(facts.targets, [Target::Unit(unit("shapes-core"))]);
        assert_eq!(facts.steps.len(), 4);
        assert!(facts.steps[0].is_empty());
    }
}
