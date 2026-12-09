//! GitHub Actions workflow files read into facts: the events that start a
//! workflow, its jobs and their steps, and the names of the secrets and
//! environment variables it uses. A value of `env:`, `with:` or `secrets:` is
//! never kept.

use std::collections::HashSet;
use std::fmt;

use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_saphyr::{DuplicateKeyPolicy, Spanned};

/// A workflow file larger than this is not read. Each `\r\n` counts as one
/// byte, so a file has one size whatever its line endings.
pub(crate) const MAX_WORKFLOW_BYTES: usize = 512 * 1024;

/// The keys of an event that narrow when it starts the workflow.
const FILTER_KEYS: [&str; 7] = [
    "branches",
    "branches-ignore",
    "tags",
    "tags-ignore",
    "paths",
    "paths-ignore",
    "types",
];

/// One workflow file as facts, every list in the order of the file.
///
/// An alias copies a scalar wherever it is used, so a file that aliases a
/// value of `env:` into `name:` shows that value there: that is what the
/// YAML says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workflow {
    pub name: Option<String>,
    pub triggers: Vec<Trigger>,
    pub jobs: Vec<Job>,
    /// The names of the variables the workflow sets at its top level.
    pub env: Vec<String>,
    /// `defaults.run.working-directory`, as written.
    pub working_directory: Option<String>,
    /// Why the file could not be read as a workflow: one line that holds
    /// nothing copied from the file. Everything else is empty then.
    pub problem: Option<String>,
}

/// An event under `on:`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    pub event: String,
    /// `branches`, `paths`, `types` and the like with their values as
    /// written; `schedule` gives one filter `cron`.
    pub filters: Vec<(String, Vec<String>)>,
    /// The names of the inputs of `workflow_dispatch` and `workflow_call`.
    pub inputs: Vec<String>,
    /// The names of the secrets `workflow_call` asks for.
    pub secrets: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub name: Option<String>,
    pub needs: Vec<String>,
    pub runs_on: Option<String>,
    /// Each key of `strategy.matrix` with its values.
    pub matrix: Vec<(String, String)>,
    /// The reusable workflow a job calls, as written.
    pub uses: Option<String>,
    pub steps: Vec<Step>,
    /// The names of the secrets the job reads, `inherit` when it passes on
    /// all of them.
    pub secrets: Vec<String>,
    /// The names of the variables the job and its steps set.
    pub env: Vec<String>,
    /// `defaults.run.working-directory` of the job, as written.
    pub working_directory: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub name: Option<String>,
    pub uses: Option<String>,
    /// The script as written.
    pub run: Option<String>,
    /// `working-directory` of the step, as written.
    pub working_directory: Option<String>,
}

/// Read the text of a workflow file. A text that is not a workflow gives a
/// `Workflow` with a `problem` and nothing else.
pub(crate) fn parse_workflow(text: &str) -> Workflow {
    match read(text) {
        Ok(workflow) => workflow,
        Err(problem) => Workflow {
            problem: Some(problem),
            ..Workflow::default()
        },
    }
}

/// The problem of a file over [`MAX_WORKFLOW_BYTES`].
const TOO_LARGE: &str = "The file is larger than 512 KB, so it was not read.";

/// The problem of a file whose aliases expand to more text than it may hold.
const EXPANDED_TOO_FAR: &str =
    "The file expands to more text than it may hold, so it was not read.";

/// The most expansions of one anchor.
const MAX_EXPANSIONS_PER_ANCHOR: usize = 64;

/// The workflow of a file that is too large to read.
pub(crate) fn too_large() -> Workflow {
    Workflow {
        problem: Some(TOO_LARGE.into()),
        ..Workflow::default()
    }
}

fn read(text: &str) -> Result<Workflow, String> {
    if text.len() - text.matches("\r\n").count() > MAX_WORKFLOW_BYTES {
        return Err(TOO_LARGE.into());
    }
    // The positions of the parser count from after a byte order mark.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.trim().is_empty() {
        return Err("The file is empty.".into());
    }
    let options = serde_saphyr::options! {
        budget: serde_saphyr::budget! {
            max_depth: 48,
            max_nodes: 100_000,
            max_aliases: 2_000,
            max_anchors: 2_000,
            max_events: 400_000,
        },
        alias_limits: serde_saphyr::alias_limits! {
            max_total_replayed_events: 100_000,
            max_alias_expansions_per_anchor: MAX_EXPANSIONS_PER_ANCHOR,
        },
        duplicate_keys: DuplicateKeyPolicy::Error,
        strict_booleans: true,
        with_snippet: false,
    };
    let mut top: Node =
        serde_saphyr::from_str_with_options(text, options).map_err(|error| reason(&error))?;
    if top.scalar_bytes() > 4 * MAX_WORKFLOW_BYTES {
        return Err(EXPANDED_TOO_FAR.into());
    }
    top.resolve_numbers(text);
    match &top {
        Node::Map(_) => {}
        Node::Null if only_comments(text) => return Err("The file holds only comments.".into()),
        Node::Null => return Err("The file holds no mapping at its top level.".into()),
        _ => return Err("The top level of the file is not a mapping.".into()),
    }
    Ok(workflow_of(&top))
}

/// The position and the parser's message, with nothing of the source.
fn reason(error: &serde_saphyr::Error) -> String {
    let error = error.without_snippet();
    let at = error
        .location()
        .map(|at| format!("line {}, column {}", at.line(), at.column()));
    let message = error.to_string();
    let message = fixed_message(message.lines().next().unwrap_or("").trim());
    match at {
        Some(at) => format!("{at}: {message}"),
        None => message.to_string(),
    }
}

/// The parser's message with what it quotes from the file taken out: a
/// message that names a key, a tag or a value gets a fixed text, any other is
/// cut to 200 characters.
fn fixed_message(message: &str) -> String {
    const FIXED: [(&str, &str); 5] = [
        ("duplicate mapping key", "duplicate mapping key"),
        ("unsupported tag", "unsupported tag"),
        ("tag `", "a tag on a mapping key is not allowed"),
        ("non-finite float", "non-finite float"),
        ("The string value [", "a string value must be quoted"),
    ];
    for (start, fixed) in FIXED {
        if message.starts_with(start) {
            return fixed.to_string();
        }
    }
    // The position stands in front of the message already.
    let message = message
        .rfind(" at line ")
        .map_or(message, |at| &message[..at]);
    message.chars().take(200).collect()
}

fn only_comments(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .all(|line| line.is_empty() || line.starts_with('#'))
}

/// A YAML tree in the order of the file. Numbers keep the text they were
/// written with.
#[derive(Debug)]
enum Node {
    Null,
    Bool(bool),
    Number(Number),
    Str(String),
    Seq(Vec<Node>),
    Map(Vec<(String, Node)>),
}

#[derive(Debug)]
struct Number {
    text: String,
    /// Where the number stands in the source: byte offset and length.
    at: Option<(usize, usize)>,
}

impl Node {
    /// Replace the text of each number with the text of the source.
    fn resolve_numbers(&mut self, source: &str) {
        match self {
            Node::Number(number) => {
                let raw = number
                    .at
                    .and_then(|(offset, len)| source.get(offset..offset.checked_add(len)?));
                if let Some(raw) = raw.filter(|raw| plausible_number(raw, &number.text)) {
                    number.text = raw.to_string();
                }
            }
            Node::Seq(items) => items
                .iter_mut()
                .for_each(|item| item.resolve_numbers(source)),
            Node::Map(entries) => entries
                .iter_mut()
                .for_each(|(_, value)| value.resolve_numbers(source)),
            Node::Null | Node::Bool(_) | Node::Str(_) => {}
        }
    }

    /// The bytes of every scalar of the tree, keys included.
    fn scalar_bytes(&self) -> usize {
        match self {
            Node::Str(text) => text.len(),
            Node::Number(number) => number.text.len(),
            Node::Seq(items) => items.iter().map(Node::scalar_bytes).sum(),
            Node::Map(entries) => entries
                .iter()
                .map(|(key, value)| key.len() + value.scalar_bytes())
                .sum(),
            Node::Null | Node::Bool(_) => 0,
        }
    }

    fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Node::Map(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn text(&self) -> Option<String> {
        match self {
            Node::Str(text) => Some(text.clone()),
            Node::Number(number) => Some(number.text.clone()),
            Node::Bool(value) => Some(value.to_string()),
            _ => None,
        }
    }

    /// A scalar as one value, a sequence as its scalars.
    fn texts(&self) -> Vec<String> {
        match self {
            Node::Seq(items) => items.iter().filter_map(Node::text).collect(),
            other => other.text().into_iter().collect(),
        }
    }

    /// The keys of a mapping, none for anything else.
    fn keys(&self) -> Vec<String> {
        match self {
            Node::Map(entries) => entries.iter().map(|(key, _)| key.clone()).collect(),
            _ => Vec::new(),
        }
    }
}

/// Whether `raw`, cut from the source by a position, is a number as written
/// and agrees with the number `formatted` that the parser read.
fn plausible_number(raw: &str, formatted: &str) -> bool {
    let unsigned = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    let shaped = raw.len() <= 64
        && unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        && raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'));
    if !shaped {
        return false;
    }
    match (
        raw.replace('_', "").parse::<f64>(),
        formatted.parse::<f64>(),
    ) {
        (Ok(a), Ok(b)) => a == b,
        _ => radix_value(raw).is_some_and(|value| formatted.parse::<i128>() == Ok(value)),
    }
}

/// The value of an integer written with a `0x`, `0o` or `0b` prefix, with an
/// optional sign and `_` separators.
fn radix_value(raw: &str) -> Option<i128> {
    let digits = raw.replace('_', "");
    let (negative, unsigned) = match digits.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, digits.strip_prefix('+').unwrap_or(&digits)),
    };
    let (radix, body) = if let Some(body) = unsigned.strip_prefix("0x") {
        (16, body)
    } else if let Some(body) = unsigned.strip_prefix("0o") {
        (8, body)
    } else {
        (2, unsigned.strip_prefix("0b")?)
    };
    let value = i128::from_str_radix(body, radix).ok()?;
    Some(if negative { -value } else { value })
}

impl<'de> Deserialize<'de> for Node {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let spanned = Spanned::<Shape>::deserialize(deserializer)?;
        let mut node = spanned.value.0;
        if let Node::Number(number) = &mut node {
            let span = spanned.defined.span();
            if let (Some(offset), Some(len)) = (span.byte_offset(), span.byte_len())
                && let (Ok(offset), Ok(len)) = (usize::try_from(offset), usize::try_from(len))
            {
                number.at = Some((offset, len));
            }
        }
        Ok(node)
    }
}

/// What a node reads as before its position is known.
struct Shape(Node);

impl<'de> Deserialize<'de> for Shape {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ShapeVisitor).map(Shape)
    }
}

struct ShapeVisitor;

impl ShapeVisitor {
    fn number(text: String) -> Node {
        Node::Number(Number { text, at: None })
    }
}

impl<'de> Visitor<'de> for ShapeVisitor {
    type Value = Node;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a YAML value")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Node, E> {
        Ok(Node::Bool(value))
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<Node, E> {
        Ok(Self::number(value.to_string()))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Node, E> {
        Ok(Self::number(value.to_string()))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<Node, E> {
        Ok(Self::number(value.to_string()))
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Node, E> {
        Ok(Node::Str(value.to_string()))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Node, E> {
        Ok(Node::Str(value))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }

    fn visit_none<E: de::Error>(self) -> Result<Node, E> {
        Ok(Node::Null)
    }

    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<Node, D::Error> {
        Node::deserialize(deserializer)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Node, A::Error> {
        let mut items = Vec::new();
        while let Some(item) = seq.next_element::<Node>()? {
            items.push(item);
        }
        Ok(Node::Seq(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Node, A::Error> {
        let mut entries = Vec::new();
        while let Some(Key(key)) = map.next_key::<Key>()? {
            entries.push((key, map.next_value::<Node>()?));
        }
        Ok(Node::Map(entries))
    }
}

/// A mapping key: any scalar, as its text.
struct Key(String);

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(KeyVisitor).map(Key)
    }
}

struct KeyVisitor;

impl Visitor<'_> for KeyVisitor {
    type Value = String;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a scalar key")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<String, E> {
        Ok(value.to_string())
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<String, E> {
        Ok(value.to_string())
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<String, E> {
        Ok(value.to_string())
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<String, E> {
        Ok(value.to_string())
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<String, E> {
        Ok(value.to_string())
    }

    fn visit_unit<E: de::Error>(self) -> Result<String, E> {
        Ok("null".to_string())
    }
}

fn workflow_of(top: &Node) -> Workflow {
    // YAML 1.1 reads the key `on` as the boolean `true`.
    let on = top.get("on").or_else(|| top.get("true"));
    Workflow {
        name: top.get("name").and_then(Node::text),
        triggers: on.map(triggers_of).unwrap_or_default(),
        jobs: match top.get("jobs") {
            Some(Node::Map(jobs)) => jobs.iter().map(|(id, job)| job_of(id, job)).collect(),
            _ => Vec::new(),
        },
        env: top.get("env").map(Node::keys).unwrap_or_default(),
        working_directory: default_directory(top),
        problem: None,
    }
}

/// `defaults.run.working-directory` of a workflow or a job.
fn default_directory(node: &Node) -> Option<String> {
    node.get("defaults")?
        .get("run")?
        .get("working-directory")
        .and_then(Node::text)
}

fn triggers_of(on: &Node) -> Vec<Trigger> {
    let plain = |event: String| Trigger {
        event,
        ..Trigger::default()
    };
    match on {
        Node::Str(event) => vec![plain(event.clone())],
        Node::Seq(_) => on.texts().into_iter().map(plain).collect(),
        Node::Map(events) => events
            .iter()
            .map(|(event, value)| trigger_of(event, value))
            .collect(),
        _ => Vec::new(),
    }
}

fn trigger_of(event: &str, value: &Node) -> Trigger {
    let mut trigger = Trigger {
        event: event.to_string(),
        ..Trigger::default()
    };
    if event == "schedule" {
        let crons: Vec<String> = match value {
            Node::Seq(items) => items
                .iter()
                .filter_map(|item| item.get("cron").and_then(Node::text))
                .collect(),
            _ => Vec::new(),
        };
        if !crons.is_empty() {
            trigger.filters.push(("cron".into(), crons));
        }
        return trigger;
    }
    if let Node::Map(entries) = value {
        for (key, filter) in entries {
            if FILTER_KEYS.contains(&key.as_str()) {
                trigger.filters.push((key.clone(), filter.texts()));
            }
        }
    }
    if matches!(event, "workflow_dispatch" | "workflow_call") {
        trigger.inputs = value.get("inputs").map(Node::keys).unwrap_or_default();
    }
    if event == "workflow_call" {
        trigger.secrets = value.get("secrets").map(Node::keys).unwrap_or_default();
    }
    trigger
}

fn job_of(id: &str, job: &Node) -> Job {
    Job {
        id: id.to_string(),
        name: job.get("name").and_then(Node::text),
        needs: job.get("needs").map(Node::texts).unwrap_or_default(),
        runs_on: job.get("runs-on").and_then(runs_on_of),
        matrix: job
            .get("strategy")
            .and_then(|strategy| strategy.get("matrix"))
            .map(matrix_of)
            .unwrap_or_default(),
        uses: job.get("uses").and_then(Node::text),
        steps: match job.get("steps") {
            Some(Node::Seq(steps)) => steps
                .iter()
                .filter(|step| matches!(step, Node::Map(_)))
                .map(|step| Step {
                    name: step.get("name").and_then(Node::text),
                    uses: step.get("uses").and_then(Node::text),
                    run: step.get("run").and_then(Node::text),
                    working_directory: step.get("working-directory").and_then(Node::text),
                })
                .collect(),
            _ => Vec::new(),
        },
        secrets: secrets_of(job),
        env: job_env_of(job),
        working_directory: default_directory(job),
    }
}

fn runs_on_of(runs_on: &Node) -> Option<String> {
    let shown = match runs_on {
        Node::Seq(_) => Some(runs_on.texts().join(", ")),
        Node::Map(_) => {
            let mut parts = Vec::new();
            if let Some(group) = runs_on.get("group").and_then(Node::text) {
                parts.push(format!("group: {group}"));
            }
            if let Some(labels) = runs_on.get("labels") {
                parts.push(format!("labels: {}", labels.texts().join(", ")));
            }
            Some(parts.join(", "))
        }
        other => other.text(),
    };
    shown.filter(|shown| !shown.is_empty())
}

fn matrix_of(matrix: &Node) -> Vec<(String, String)> {
    match matrix {
        Node::Map(entries) => entries
            .iter()
            .map(|(key, value)| {
                let shown = match (key.as_str(), value) {
                    ("include" | "exclude", Node::Seq(items)) => {
                        format!("{} entries", items.len())
                    }
                    _ => matrix_values(value),
                };
                (key.clone(), shown)
            })
            .collect(),
        other => other
            .text()
            .map(|expression| vec![(String::new(), expression)])
            .unwrap_or_default(),
    }
}

/// The values of one matrix key: scalars as written, a nested value as its
/// keys or its scalars.
fn matrix_values(value: &Node) -> String {
    let one = |item: &Node| match item {
        Node::Map(_) => item.keys().join("/"),
        Node::Seq(inner) => inner
            .iter()
            .filter_map(Node::text)
            .collect::<Vec<_>>()
            .join("/"),
        Node::Null => "null".to_string(),
        other => other.text().unwrap_or_default(),
    };
    match value {
        Node::Seq(items) => items.iter().map(one).collect::<Vec<_>>().join(", "),
        Node::Map(_) => value.keys().join(", "),
        other => one(other),
    }
}

/// Distinct names in the order of first appearance.
#[derive(Default)]
struct Names {
    list: Vec<String>,
    seen: HashSet<String>,
}

impl Names {
    fn push(&mut self, name: String) {
        if !name.is_empty() && self.seen.insert(name.clone()) {
            self.list.push(name);
        }
    }

    fn push_all(&mut self, names: Vec<String>) {
        names.into_iter().for_each(|name| self.push(name));
    }
}

/// The names `X` of every `secrets.X` and `secrets['X']` in the expressions
/// of the string values of `node`: those inside `${{ }}` anywhere, and the
/// whole value of an `if:` key.
fn secrets_in(node: &Node, out: &mut Names) {
    match node {
        Node::Str(text) => secrets_in_braces(text, out),
        Node::Seq(items) => items.iter().for_each(|item| secrets_in(item, out)),
        Node::Map(entries) => {
            for (key, value) in entries {
                match value {
                    Node::Str(text) if key == "if" => {
                        secrets_in_expression(text, out);
                    }
                    other => secrets_in(other, out),
                }
            }
        }
        Node::Null | Node::Bool(_) | Node::Number(_) => {}
    }
}

/// The expressions between `${{` and `}}` of a text.
fn secrets_in_braces(text: &str, out: &mut Names) {
    let mut rest = text;
    while let Some(start) = rest.find("${{") {
        let inner = &rest[start + 3..];
        let end = inner.find("}}").unwrap_or(inner.len());
        secrets_in_expression(&inner[..end], out);
        rest = &inner[end..];
    }
}

fn secrets_in_expression(expression: &str, out: &mut Names) {
    const NEEDLE: &str = "secrets";
    let name_of = |text: &str| -> String {
        text.chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect()
    };
    for (at, _) in expression.match_indices(NEEDLE) {
        let before = expression[..at].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')) {
            continue;
        }
        let after = &expression[at + NEEDLE.len()..];
        if let Some(name) = after.strip_prefix('.') {
            out.push(name_of(name));
        } else if let Some(bracket) = after.strip_prefix('[')
            && let Some(quoted) = bracket.strip_prefix(['\'', '"'])
        {
            let name = name_of(quoted);
            if quoted[name.len()..].starts_with(['\'', '"']) {
                out.push(name);
            }
        }
    }
}

/// The secrets of a job in the order of the file: the names it passes in
/// its own `secrets:` and those it reads in an expression.
fn secrets_of(job: &Node) -> Vec<String> {
    let Node::Map(entries) = job else {
        return Vec::new();
    };
    let mut out = Names::default();
    for (key, value) in entries {
        if key == "secrets" {
            match value {
                Node::Str(text) if text == "inherit" => out.push(text.clone()),
                Node::Map(_) => out.push_all(value.keys()),
                _ => {}
            }
        }
        secrets_in(value, &mut out);
    }
    out.list
}

/// The names of the `env:` mappings of a job and of its steps.
fn job_env_of(job: &Node) -> Vec<String> {
    let Node::Map(entries) = job else {
        return Vec::new();
    };
    let mut out = Names::default();
    for (key, value) in entries {
        match (key.as_str(), value) {
            ("env", _) => out.push_all(value.keys()),
            ("steps", Node::Seq(steps)) => {
                for step in steps {
                    if let Some(env) = step.get("env") {
                        out.push_all(env.keys());
                    }
                }
            }
            _ => {}
        }
    }
    out.list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kv(pairs: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect()))
            .collect()
    }

    fn events(workflow: &Workflow) -> Vec<&str> {
        workflow.triggers.iter().map(|t| t.event.as_str()).collect()
    }

    fn problem(text: &str) -> String {
        let workflow = parse_workflow(text);
        assert_eq!(
            Workflow {
                problem: None,
                ..workflow.clone()
            },
            Workflow::default(),
            "a problem leaves nothing else"
        );
        workflow.problem.expect("a problem")
    }

    #[test]
    fn on_as_a_string_a_list_and_a_mapping() {
        let one = parse_workflow("on: push\njobs: {}\n");
        assert_eq!(events(&one), ["push"]);
        assert!(one.triggers[0].filters.is_empty());
        let many = parse_workflow("on: [push, pull_request]\n");
        assert_eq!(events(&many), ["push", "pull_request"]);
        let map = parse_workflow("on:\n  pull_request:\n  push:\n    branches: main\n");
        assert_eq!(events(&map), ["pull_request", "push"]);
        assert_eq!(map.triggers[1].filters, kv(&[("branches", &["main"])]));
    }

    #[test]
    fn the_key_on_arrives_as_text_and_the_key_true_reads_the_same() {
        // With the options used here the key arrives as the text `on`; a
        // file that writes `true:` is read the same way.
        let plain = parse_workflow("on: push\n");
        assert_eq!(events(&plain), ["push"]);
        let quoted = parse_workflow("\"on\": push\n");
        assert_eq!(events(&quoted), ["push"]);
        let boolean = parse_workflow("true: push\n");
        assert_eq!(events(&boolean), ["push"]);
        // `strict_booleans` keeps `on` and `y` text, as YAML 1.2 does; the
        // parser's default reads the key `on` as the boolean `true`.
        let strict: Node = serde_saphyr::from_str_with_options(
            "on: push\n",
            serde_saphyr::options! { strict_booleans: true },
        )
        .unwrap();
        assert_eq!(strict.keys(), ["on"]);
        let loose: Node = serde_saphyr::from_str("on: push\n").unwrap();
        assert_eq!(loose.keys(), ["true"]);
    }

    #[test]
    fn filters_and_the_schedule() {
        let text = "on:\n  push:\n    branches: [main, 'release/**']\n    branches-ignore: [wip]\n    tags: v*\n    tags-ignore: [old]\n    paths: ['src/**']\n    paths-ignore: ['docs/**']\n  pull_request:\n    types: [opened, synchronize]\n    other: ignored\n  schedule:\n    - cron: '0 3 * * 1'\n    - cron: '0 4 * * *'\n";
        let workflow = parse_workflow(text);
        assert_eq!(events(&workflow), ["push", "pull_request", "schedule"]);
        assert_eq!(
            workflow.triggers[0].filters,
            kv(&[
                ("branches", &["main", "release/**"]),
                ("branches-ignore", &["wip"]),
                ("tags", &["v*"]),
                ("tags-ignore", &["old"]),
                ("paths", &["src/**"]),
                ("paths-ignore", &["docs/**"]),
            ])
        );
        assert_eq!(
            workflow.triggers[1].filters,
            kv(&[("types", &["opened", "synchronize"])])
        );
        assert_eq!(
            workflow.triggers[2].filters,
            kv(&[("cron", &["0 3 * * 1", "0 4 * * *"])])
        );
    }

    #[test]
    fn inputs_and_secrets_of_dispatch_and_call() {
        let text = "on:\n  workflow_dispatch:\n    inputs:\n      tag:\n        default: SECRETDEFAULT\n      dry-run:\n        type: boolean\n  workflow_call:\n    inputs:\n      target:\n        type: string\n    secrets:\n      TOKEN:\n        required: true\n      OTHER: {}\n";
        let workflow = parse_workflow(text);
        assert_eq!(workflow.triggers[0].inputs, ["tag", "dry-run"]);
        assert!(workflow.triggers[0].secrets.is_empty());
        assert_eq!(workflow.triggers[1].inputs, ["target"]);
        assert_eq!(workflow.triggers[1].secrets, ["TOKEN", "OTHER"]);
        let json = serde_json::to_string(&workflow).unwrap();
        assert!(!json.contains("SECRETDEFAULT"), "{json}");
    }

    #[test]
    fn needs_as_a_string_and_as_a_list_and_the_order_of_jobs() {
        let text = "on: push\njobs:\n  zeta:\n    runs-on: ubuntu-latest\n  alpha:\n    needs: zeta\n  mid:\n    needs: [zeta, alpha]\n";
        let workflow = parse_workflow(text);
        let ids: Vec<&str> = workflow.jobs.iter().map(|j| j.id.as_str()).collect();
        assert_eq!(ids, ["zeta", "alpha", "mid"]);
        assert!(workflow.jobs[0].needs.is_empty());
        assert_eq!(workflow.jobs[1].needs, ["zeta"]);
        assert_eq!(workflow.jobs[2].needs, ["zeta", "alpha"]);
    }

    #[test]
    fn runs_on_as_a_string_a_list_and_a_mapping() {
        let text = "jobs:\n  a:\n    runs-on: ubuntu-latest\n  b:\n    runs-on: [self-hosted, linux]\n  c:\n    runs-on:\n      group: big\n      labels: [x64, gpu]\n  d:\n    runs-on: ${{ matrix.os }}\n  e:\n    runs-on:\n      labels: arm\n  f: {}\n";
        let jobs = parse_workflow(text).jobs;
        let runs: Vec<Option<&str>> = jobs.iter().map(|j| j.runs_on.as_deref()).collect();
        assert_eq!(
            runs,
            [
                Some("ubuntu-latest"),
                Some("self-hosted, linux"),
                Some("group: big, labels: x64, gpu"),
                Some("${{ matrix.os }}"),
                Some("labels: arm"),
                None
            ]
        );
    }

    #[test]
    fn a_matrix_in_its_forms() {
        let text = "jobs:\n  a:\n    strategy:\n      matrix:\n        os: [ubuntu-latest, windows-latest]\n        node: [18, 3.10, 0x1F]\n        single: one\n        shape:\n          wide: 1\n          tall: 2\n        pairs:\n          - {a: 1, b: 2}\n          - [x, y]\n        include:\n          - os: macos\n          - os: arm\n        exclude:\n          - os: windows-latest\n  b:\n    strategy:\n      matrix: ${{ fromJSON(needs.plan.outputs.matrix) }}\n  c:\n    strategy:\n      fail-fast: false\n";
        let jobs = parse_workflow(text).jobs;
        let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
        assert_eq!(
            jobs[0].matrix,
            [
                pair("os", "ubuntu-latest, windows-latest"),
                pair("node", "18, 3.10, 0x1F"),
                pair("single", "one"),
                pair("shape", "wide, tall"),
                pair("pairs", "a/b, x/y"),
                pair("include", "2 entries"),
                pair("exclude", "1 entries"),
            ]
        );
        assert_eq!(
            jobs[1].matrix,
            [pair("", "${{ fromJSON(needs.plan.outputs.matrix) }}")]
        );
        assert!(jobs[2].matrix.is_empty());
    }

    #[test]
    fn a_job_that_calls_a_reusable_workflow() {
        let text = "jobs:\n  call:\n    uses: ./.github/workflows/build.yml\n    with:\n      flavor: WITHVALUE\n    secrets: inherit\n  remote:\n    uses: org/repo/.github/workflows/w.yml@v1\n    secrets:\n      token: ${{ secrets.DEPLOY_TOKEN }}\n      plain: LITERALSECRET\n";
        let workflow = parse_workflow(text);
        assert_eq!(
            workflow.jobs[0].uses.as_deref(),
            Some("./.github/workflows/build.yml")
        );
        assert!(workflow.jobs[0].steps.is_empty());
        assert_eq!(workflow.jobs[0].secrets, ["inherit"]);
        assert_eq!(workflow.jobs[1].secrets, ["token", "plain", "DEPLOY_TOKEN"]);
        let json = serde_json::to_string(&workflow).unwrap();
        assert!(!json.contains("LITERALSECRET") && !json.contains("WITHVALUE"));
    }

    #[test]
    fn steps_with_run_and_uses_and_expressions_as_written() {
        let text = "jobs:\n  a:\n    name: Check ${{ github.ref }}\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - name: Test\n        run: |\n          cargo test\n          echo \"${{ github.sha }}\"\n      - run: cargo fmt --check\n      - not a mapping\n";
        let job = &parse_workflow(text).jobs[0];
        assert_eq!(job.name.as_deref(), Some("Check ${{ github.ref }}"));
        assert_eq!(job.steps.len(), 3);
        assert_eq!(job.steps[0].uses.as_deref(), Some("actions/checkout@v4"));
        assert_eq!(job.steps[0].run, None);
        assert_eq!(job.steps[1].name.as_deref(), Some("Test"));
        assert_eq!(
            job.steps[1].run.as_deref(),
            Some("cargo test\necho \"${{ github.sha }}\"\n")
        );
        assert_eq!(job.steps[2].run.as_deref(), Some("cargo fmt --check"));
    }

    #[test]
    fn secrets_and_env_by_name_in_the_order_of_the_file() {
        let text = "name: N\nenv:\n  TOP: topvalue\n  SECOND: ${{ secrets.TOPSECRET }}\njobs:\n  a:\n    env:\n      JOB_VAR: jobvalue\n    steps:\n      - run: echo ${{ secrets.ONE }} ${{ secrets.ONE }} ${{ secrets.TWO }}\n        env:\n          STEP_VAR: stepvalue\n          JOB_VAR: again\n      - uses: x/y@v1\n        with:\n          key: ${{ secrets.THREE }}\n          plain: withvalue\n        if: ${{ secrets.FOUR != '' }}\n  b:\n    steps:\n      - run: echo not-secrets.X notsecrets.Y\n";
        let workflow = parse_workflow(text);
        assert_eq!(workflow.env, ["TOP", "SECOND"]);
        assert_eq!(workflow.jobs[0].secrets, ["ONE", "TWO", "THREE", "FOUR"]);
        assert_eq!(workflow.jobs[0].env, ["JOB_VAR", "STEP_VAR"]);
        assert!(workflow.jobs[1].secrets.is_empty());
        assert!(workflow.jobs[1].env.is_empty());
    }

    #[test]
    fn no_value_of_env_with_or_secrets_is_kept() {
        let text = "env:\n  A: topenvvalue\njobs:\n  a:\n    env:\n      B: jobenvvalue\n    steps:\n      - uses: x/y@v1\n        with:\n          c: withvalue\n        env:\n          D: stepenvvalue\n  b:\n    uses: o/r/.github/workflows/w.yml@v1\n    with:\n      e: callwithvalue\n    secrets:\n      F: callsecretvalue\n";
        let workflow = parse_workflow(text);
        assert_eq!(workflow.problem, None);
        assert_eq!(workflow.jobs.len(), 2);
        let debug = format!("{workflow:?}");
        let json = serde_json::to_string(&workflow).unwrap();
        for value in [
            "topenvvalue",
            "jobenvvalue",
            "withvalue",
            "stepenvvalue",
            "callwithvalue",
            "callsecretvalue",
        ] {
            assert!(!debug.contains(value), "{value} in {debug}");
            assert!(!json.contains(value), "{value} in {json}");
        }
        assert!(json.contains("\"F\""), "{json}");
    }

    #[test]
    fn working_directories_come_from_defaults_jobs_and_steps() {
        let text = "defaults:\n  run:\n    shell: bash\n    working-directory: top\njobs:\n  a:\n    defaults:\n      run:\n        working-directory: ${{ github.workspace }}/x\n    env:\n      JOBENVVALUE: envvalue\n    steps:\n      - run: one\n        working-directory: web\n        env:\n          STEPENVVALUE: stepvalue\n      - run: two\n  b:\n    steps:\n      - run: three\n";
        let workflow = parse_workflow(text);
        assert_eq!(workflow.working_directory.as_deref(), Some("top"));
        let a = &workflow.jobs[0];
        assert_eq!(
            a.working_directory.as_deref(),
            Some("${{ github.workspace }}/x")
        );
        assert_eq!(a.steps[0].working_directory.as_deref(), Some("web"));
        assert_eq!(a.steps[1].working_directory, None);
        assert_eq!(workflow.jobs[1].working_directory, None);
        let json = serde_json::to_string(&workflow).unwrap();
        assert!(
            !json.contains("envvalue") && !json.contains("stepvalue"),
            "{json}"
        );
        let none =
            parse_workflow("defaults:\n  run: not a mapping\njobs:\n  a:\n    defaults: 5\n");
        assert_eq!(none.working_directory, None);
        assert_eq!(none.jobs[0].working_directory, None);
    }

    #[test]
    fn anchors_aliases_and_merge_keys_work_as_yaml_says() {
        let text = "defaults: &defaults\n  runs-on: ubuntu-latest\n  env:\n    SHARED: 1\njobs:\n  a:\n    <<: *defaults\n    steps:\n      - run: one\n  b:\n    <<: *defaults\n    runs-on: windows-latest\n    needs: &first a\n  c:\n    needs: *first\n";
        let workflow = parse_workflow(text);
        assert_eq!(workflow.problem, None);
        assert_eq!(workflow.jobs.len(), 3);
        assert_eq!(workflow.jobs[0].runs_on.as_deref(), Some("ubuntu-latest"));
        assert_eq!(workflow.jobs[0].env, ["SHARED"]);
        assert_eq!(workflow.jobs[1].runs_on.as_deref(), Some("windows-latest"));
        assert_eq!(workflow.jobs[1].needs, ["a"]);
        assert_eq!(workflow.jobs[2].needs, ["a"]);
    }

    #[test]
    fn numbers_keep_the_text_they_were_written_with() {
        let text = "jobs:\n  a:\n    strategy:\n      matrix:\n        python: [3.10, 3.9, 1e3, 007]\n        n: 0o17\n";
        let workflow = parse_workflow(text);
        assert_eq!(
            workflow.jobs[0].matrix[0],
            ("python".to_string(), "3.10, 3.9, 1e3, 007".to_string())
        );
        assert_eq!(workflow.jobs[0].matrix[1].1, "0o17");
    }

    #[test]
    fn a_name_that_is_a_number_or_a_boolean_reads_as_text() {
        let workflow = parse_workflow("name: 1.20\njobs:\n  a:\n    name: true\n");
        assert_eq!(workflow.name.as_deref(), Some("1.20"));
        assert_eq!(workflow.jobs[0].name.as_deref(), Some("true"));
    }

    #[test]
    fn a_key_that_is_not_text_becomes_its_text() {
        let workflow = parse_workflow("jobs:\n  1:\n    needs: 2\n  true:\n    runs-on: x\n");
        assert_eq!(workflow.jobs[0].id, "1");
        assert_eq!(workflow.jobs[0].needs, ["2"]);
        assert_eq!(workflow.jobs[1].id, "true");
    }

    #[test]
    fn a_file_without_a_workflow_is_a_problem_with_a_fixed_sentence() {
        assert_eq!(problem(""), "The file is empty.");
        assert_eq!(problem("  \n\n"), "The file is empty.");
        assert_eq!(
            problem("# only\n  # comments\n"),
            "The file holds only comments."
        );
        assert_eq!(
            problem("- a\n- b\n"),
            "The top level of the file is not a mapping."
        );
        assert_eq!(
            problem("just text\n"),
            "The top level of the file is not a mapping."
        );
        assert_eq!(
            problem("---\n"),
            "The file holds no mapping at its top level."
        );
    }

    #[test]
    fn a_file_over_the_limit_is_not_read() {
        let big = format!("name: x\n# {}\n", "a".repeat(MAX_WORKFLOW_BYTES));
        assert_eq!(
            problem(&big),
            "The file is larger than 512 KB, so it was not read."
        );
        let at_limit = format!("name: x\n#{}", "a".repeat(MAX_WORKFLOW_BYTES - 9));
        assert_eq!(at_limit.len(), MAX_WORKFLOW_BYTES);
        assert_eq!(parse_workflow(&at_limit).problem, None);
    }

    /// A workflow file of exactly `size` bytes with line feeds only.
    fn file_of_size(size: usize) -> String {
        let mut text = String::from("name: x\n");
        while text.len() + 10 <= size {
            text.push_str("#aaaaaaaa\n");
        }
        let rest = size - text.len();
        if rest > 0 {
            text.push('#');
            text.push_str(&"a".repeat(rest - 1));
        }
        assert_eq!(text.len(), size);
        text
    }

    #[test]
    fn the_size_limit_counts_a_line_ending_as_one_byte() {
        for (size, read) in [(MAX_WORKFLOW_BYTES, true), (MAX_WORKFLOW_BYTES + 1, false)] {
            let lf = file_of_size(size);
            let crlf = lf.replace('\n', "\r\n");
            assert!(crlf.len() > MAX_WORKFLOW_BYTES + 1);
            for text in [&lf, &crlf] {
                assert_eq!(parse_workflow(text).problem.is_none(), read, "{size}");
            }
            assert_eq!(parse_workflow(&lf), parse_workflow(&crlf));
        }
    }

    #[test]
    fn a_broken_file_names_the_place_and_never_the_source() {
        for text in [
            "jobs:\n  a:\n   runs-on: x\n  b:\n runs-on: SECRETWORD\n",
            "jobs:\n  a: SECRETWORD\n  a: SECRETWORD\n",
            "jobs: [SECRETWORD\n",
            "on: push\n---\nname: SECRETWORD\n",
            "name: \"SECRETWORD\n",
            "key: value\n\tbad: SECRETWORD\n",
        ] {
            let reason = problem(text);
            assert!(!reason.contains("SECRETWORD"), "{reason}");
            assert!(!reason.contains('\n'), "{reason:?}");
            assert!(reason.starts_with("line "), "{reason}");
        }
        assert_eq!(
            problem("a: 1\na: 2\n"),
            problem("a: 1\na: 2\n"),
            "the reason is stable"
        );
    }

    #[test]
    fn a_duplicate_key_is_a_problem() {
        let reason = problem("on: push\non: pull_request\n");
        assert!(reason.starts_with("line 2, column "), "{reason}");
    }

    #[test]
    fn a_billion_laughs_file_gives_a_problem_quickly() {
        let mut text = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for i in 1..12 {
            let previous = format!("*a{}", i - 1);
            let items = vec![previous; 10].join(", ");
            text.push_str(&format!("a{i}: &a{i} [{items}]\n"));
        }
        assert!(text.len() < MAX_WORKFLOW_BYTES);
        let started = std::time::Instant::now();
        let workflow = parse_workflow(&text);
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        assert!(workflow.problem.is_some(), "{workflow:?}");
        let reason = workflow.problem.unwrap();
        assert!(!reason.contains('\n'), "{reason:?}");
    }

    #[test]
    fn a_deeply_nested_file_gives_a_problem() {
        let text = format!("a: {}{}\n", "[".repeat(5_000), "]".repeat(5_000));
        assert!(parse_workflow(&text).problem.is_some());
        let block: String = (0..400).map(|i| format!("{}k:\n", " ".repeat(i))).collect();
        assert!(parse_workflow(&block).problem.is_some());
    }

    #[test]
    fn a_typical_pair_of_workflows_reads_as_it_is_written() {
        const CI: &str = "name: CI\n\non:\n  push:\n    branches: [main]\n  pull_request:\n\nenv:\n  CARGO_TERM_COLOR: always\n\njobs:\n  check:\n    runs-on: ${{ matrix.os }}\n    strategy:\n      matrix:\n        os: [ubuntu-latest, windows-latest]\n    steps:\n      - uses: actions/checkout@v4\n      - run: cargo test --workspace --locked\n  deny:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: EmbarkStudios/cargo-deny-action@v2\n  wiki-check:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo run --locked -p codewiki -- update\n";
        const RELEASE: &str = "name: Release\non:\n  workflow_dispatch:\n    inputs:\n      tag:\n        required: true\n  push:\n    tags: ['v*']\njobs:\n  package:\n    runs-on: windows-latest\n    steps:\n      - run: ./scripts/package.ps1\n";
        let read = parse_workflow;
        let jobs = |workflow: &Workflow| -> Vec<(String, Vec<String>)> {
            workflow
                .jobs
                .iter()
                .map(|j| (j.id.clone(), j.needs.clone()))
                .collect()
        };
        let ci = read(CI);
        assert_eq!(ci.problem, None);
        assert_eq!(ci.name.as_deref(), Some("CI"));
        assert_eq!(events(&ci), ["push", "pull_request"]);
        assert_eq!(ci.triggers[0].filters, kv(&[("branches", &["main"])]));
        assert_eq!(
            jobs(&ci),
            [
                ("check".to_string(), vec![]),
                ("deny".to_string(), vec![]),
                ("wiki-check".to_string(), vec![]),
            ]
        );
        assert_eq!(ci.env, ["CARGO_TERM_COLOR"]);
        let release = read(RELEASE);
        assert_eq!(release.problem, None);
        assert_eq!(jobs(&release), [("package".to_string(), vec![])]);
        assert!(events(&release).contains(&"workflow_dispatch"));
        assert!(release.jobs[0].steps.iter().any(|s| s.run.is_some()));
    }

    fn file_with_aliases(anchor_len: usize, uses: usize) -> String {
        let mut text = format!(
            "x: &x {}\njobs:\n  a:\n    steps:\n",
            "a".repeat(anchor_len)
        );
        for _ in 0..uses {
            text.push_str("      - run: *x\n");
        }
        text
    }

    #[test]
    fn many_aliases_of_one_big_scalar_give_a_problem_quickly() {
        let text = file_with_aliases(400_000, 1_900);
        assert!(text.len() < MAX_WORKFLOW_BYTES);
        let started = std::time::Instant::now();
        let workflow = parse_workflow(&text);
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
        assert!(workflow.problem.is_some(), "{:?}", workflow.problem);
    }

    #[test]
    fn a_normal_file_may_reuse_an_anchor_a_few_times() {
        let workflow = parse_workflow(&file_with_aliases(1_000, 10));
        assert_eq!(workflow.problem, None);
        assert_eq!(workflow.jobs[0].steps.len(), 10);
    }

    #[test]
    fn expanded_text_over_the_limit_is_a_problem() {
        // Each anchor is expanded fewer times than the limit of one anchor,
        // and together they are more than the file may hold.
        let mut text = String::new();
        for i in 0..10 {
            text.push_str(&format!("k{i}: &k{i} {}\n", "b".repeat(40_000)));
        }
        text.push_str("jobs:\n  a:\n    steps:\n");
        for i in 0..10 {
            for _ in 0..9 {
                text.push_str(&format!("      - run: *k{i}\n"));
            }
        }
        assert!(text.len() < MAX_WORKFLOW_BYTES);
        let reason = problem(&text);
        assert_eq!(reason, EXPANDED_TOO_FAR);
    }

    #[test]
    fn a_problem_never_quotes_a_key_an_anchor_or_a_tag_of_the_file() {
        for text in [
            "SECRETWORD: 1\nSECRETWORD: 2\n",
            "a: *SECRETWORD\n",
            "a: &SECRETWORD 1\nb: *SECRETWORD2\n",
            "a: .nan\nb: !!float SECRETWORD\n",
        ] {
            let reason = problem(text);
            assert!(!reason.contains("SECRETWORD"), "{reason}");
            assert!(reason.chars().count() <= 230, "{reason}");
        }
        assert_eq!(
            problem("k: 1\nk: 2\n"),
            "line 2, column 1: duplicate mapping key"
        );
        assert_eq!(
            problem("a: *x\n"),
            "line 1, column 4: alias references unknown anchor"
        );
    }

    fn matrix_text(file: &str) -> String {
        parse_workflow(file).jobs[0].matrix[0].1.clone()
    }

    #[test]
    fn a_number_is_read_from_the_source_only_where_it_stands() {
        let body = "jobs:\n  a:\n    strategy:\n      matrix:\n        v: [3.10, 0x1F]\n";
        assert_eq!(matrix_text(body), "3.10, 0x1F");
        assert_eq!(matrix_text(&format!("\u{feff}{body}")), "3.10, 0x1F");
        assert_eq!(matrix_text(&body.replace('\n', "\r\n")), "3.10, 0x1F");
        let multibyte = "\u{e9}: 1\n\u{65e5}\u{672c}: \"x\"\njobs:\n  a:\n    strategy:\n      matrix:\n        v: [3.10, 2.0]\n";
        assert_eq!(matrix_text(multibyte), "3.10, 2.0");
        let anchored =
            "n: &n 5.50\njobs:\n  a:\n    strategy:\n      matrix:\n        v: [*n, &m 7.10, *m]\n";
        assert_eq!(matrix_text(anchored), "5.50, 7.10, 7.10");
    }

    #[test]
    fn only_a_number_as_written_replaces_the_formatted_one() {
        assert!(plausible_number("3.10", "3.1"));
        assert!(plausible_number("-0x1F", "-31"));
        assert!(plausible_number(".5", "0.5"));
        assert!(plausible_number("1_000", "1000"));
        assert!(!plausible_number("a: SECRET", "3.1"));
        assert!(!plausible_number("abc", "3.1"));
        assert!(!plausible_number("1 2", "1"));
        assert!(!plausible_number("", "1"));
        assert!(!plausible_number(&"1".repeat(65), "1"));
        assert!(!plausible_number("4.20", "3.1"));
        // A span that landed on another token keeps the formatted number.
        assert!(!plausible_number("5Gi", "5"));
        assert!(!plausible_number("1abc", "1"));
        assert!(!plausible_number("0x1F", "30"));
        assert!(plausible_number("0o17", "15"));
        assert!(plausible_number("+0b1_01", "5"));
    }

    #[test]
    fn secrets_are_read_from_expressions_only() {
        let text = "jobs:\n  a:\n    steps:\n      - run: ./scripts/secrets.sh\n      - run: echo secrets.PLAIN\n      - run: echo ${{ secrets.IN_BRACES }} and ${{ format('{0}', secrets['BRACKET']) }}\n      - run: echo ${{ secrets[\"DOUBLE\"] }}\n      - if: secrets.IN_IF != ''\n        run: x\n      - if: ${{ secrets.IN_IF_BRACES }}\n        run: y\n      - run: echo ${{ my-secrets.NOT }} ${{ xsecrets.NOT }}\n      - name: secrets.NOT_AN_EXPRESSION\n        run: z\n      - run: echo ${{ fromJSON(secrets.E).x }}\n      - run: echo ${{ secrets.F}}${{secrets.G }}\n      - run: echo ${{ secrets.H\n";
        let job = &parse_workflow(text).jobs[0];
        assert_eq!(
            job.secrets,
            [
                "IN_BRACES",
                "BRACKET",
                "DOUBLE",
                "IN_IF",
                "IN_IF_BRACES",
                "E",
                "F",
                "G",
                // An expression left open reads to the end of the text.
                "H"
            ]
        );
    }

    #[test]
    fn runs_on_without_a_value_is_none() {
        let text = "jobs:\n  a:\n    runs-on: []\n  b:\n    runs-on:\n      other: 1\n  c:\n    runs-on:\n";
        let jobs = parse_workflow(text).jobs;
        assert!(jobs.iter().all(|j| j.runs_on.is_none()), "{jobs:?}");
    }

    #[test]
    fn a_null_in_a_matrix_is_written_null() {
        let text = "jobs:\n  a:\n    strategy:\n      matrix:\n        v: [a, ~, b]\n        w:\n";
        let matrix = &parse_workflow(text).jobs[0].matrix;
        assert_eq!(matrix[0].1, "a, null, b");
        assert_eq!(matrix[1].1, "null");
    }

    #[test]
    fn a_job_with_tens_of_thousands_of_names_is_read_at_once() {
        let mut text = String::from("jobs:\n  a:\n    env:\n");
        for i in 0..20_000 {
            text.push_str(&format!("      V{i}: 1\n"));
        }
        let started = std::time::Instant::now();
        let job = &parse_workflow(&text).jobs[0];
        assert_eq!(job.env.len(), 20_000);
        assert_eq!(job.env[0], "V0");
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn odd_shapes_read_as_far_as_they_go() {
        let w = parse_workflow(
            "on:\njobs:\n  a: just text\n  b:\n    steps: not a list\n  c:\n    steps:\n      - a string\n      - run: x\n  d: [1, 2]\n",
        );
        assert_eq!(w.problem, None);
        assert!(w.triggers.is_empty());
        let ids: Vec<&str> = w.jobs.iter().map(|j| j.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c", "d"]);
        assert!(w.jobs[0].steps.is_empty() && w.jobs[1].steps.is_empty());
        assert_eq!(w.jobs[2].steps.len(), 1);
        let on = parse_workflow("on: 5\n");
        assert!(on.triggers.is_empty() && on.problem.is_none());
    }

    #[test]
    fn keys_that_are_sequences_mappings_or_aliases() {
        for text in ["? [a, b]\n: 1\n", "? {a: 1}\n: 2\n", "x: &k name\n*k : 1\n"] {
            let w = parse_workflow(text);
            // Either read or a problem; never a panic, and a problem leaves
            // nothing else.
            if w.problem.is_some() {
                assert_eq!(Workflow { problem: None, ..w }, Workflow::default());
            }
        }
        let w = parse_workflow("x: &k name\n*k : 1\njobs: {}\n");
        assert_eq!(w.problem, None);
    }

    #[test]
    fn a_file_indented_with_tabs_is_a_problem() {
        let reason = problem("jobs:\n\ta:\n\t\tx: 1\n");
        assert!(reason.starts_with("line "), "{reason}");
    }

    #[test]
    fn no_value_is_kept_beside_the_working_directories() {
        let text = "env:\n  A: topvalue\ndefaults:\n  run:\n    working-directory: wfdir\njobs:\n  a:\n    env:\n      B: jobvalue\n    defaults:\n      run:\n        working-directory: jobdir\n    steps:\n      - uses: x/y@v1\n        working-directory: stepdir\n        with:\n          c: withvalue\n        env:\n          D: stepvalue\n  b:\n    uses: o/r/.github/workflows/w.yml@v1\n    secrets:\n      F: secretvalue\n";
        let workflow = parse_workflow(text);
        let debug = format!("{workflow:?}");
        let json = serde_json::to_string(&workflow).unwrap();
        for value in [
            "topvalue",
            "jobvalue",
            "withvalue",
            "stepvalue",
            "secretvalue",
        ] {
            assert!(!debug.contains(value) && !json.contains(value), "{value}");
        }
        for kept in ["wfdir", "jobdir", "stepdir"] {
            assert!(json.contains(kept), "{kept}");
        }
    }

    #[test]
    fn no_value_is_kept_from_a_file_that_also_has_names_and_runners() {
        let text = "name: wfname\nenv:\n  A: topvalue\njobs:\n  a:\n    name: jobname\n    runs-on: ubuntu-latest\n    strategy:\n      matrix:\n        os: [linux]\n    env:\n      B: jobvalue\n    steps:\n      - name: stepname\n        uses: x/y@v1\n        with:\n          c: withvalue\n        env:\n          D: stepvalue\n  b:\n    uses: o/r/.github/workflows/w.yml@v1\n    with:\n      e: callvalue\n    secrets:\n      F: secretvalue\n";
        let workflow = parse_workflow(text);
        let debug = format!("{workflow:?}");
        let json = serde_json::to_string(&workflow).unwrap();
        for value in [
            "topvalue",
            "jobvalue",
            "withvalue",
            "stepvalue",
            "callvalue",
            "secretvalue",
        ] {
            assert!(!debug.contains(value) && !json.contains(value), "{value}");
        }
        for kept in ["jobname", "stepname", "ubuntu-latest", "linux", "wfname"] {
            assert!(json.contains(kept), "{kept}");
        }
    }

    #[test]
    fn an_alias_copies_a_scalar_wherever_it_is_used() {
        // What the YAML says: a value of `env:` aliased into `name:` shows
        // there, and nowhere else.
        let w = parse_workflow("env:\n  A: &v shown\nname: *v\n");
        assert_eq!(w.name.as_deref(), Some("shown"));
        assert_eq!(w.env, ["A"]);
    }
}
