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
mod tests;
