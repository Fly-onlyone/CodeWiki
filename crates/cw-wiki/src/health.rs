//! Code health: dead code, documentation drift and per-file health scores.
//!
//! Every detector here is written from first principles against CodeWiki's own
//! index. Findings state how sure they are, because name resolution runs
//! without a compiler.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use cw_core::{Confidence, EdgeKind, Result, Symbol, SymbolKind, VAULT_DIR, Visibility};
use cw_index::Index;
use cw_parse::{CFG_TEST_ATTR, EXTENSION_ATTR, GENERATED_ATTR, KOTEST_ATTR};
use cw_vault::lifecycle::{self, NoteState};
use cw_vault::{Gone, Note, VaultMeta};
use serde::{Deserialize, Serialize};

use crate::analyze::DEPENDENCY_KINDS;
use crate::units::{is_csharp_test_attribute, is_kotlin_entry, is_test_file};

/// How sure the index is that a symbol is unused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Certainty {
    /// Could be reached in ways the index cannot see.
    Possible,
    /// Private, unreferenced, and carries no attribute that could wire it up.
    Likely,
}

/// A symbol that nothing references, with where it is and why it is listed. `lines` is its length in lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadSymbol {
    pub qualified: String,
    pub kind: String,
    pub file: String,
    pub line: u32,
    pub lines: u32,
    pub certainty: Certainty,
    pub reason: String,
}

/// Attributes that only describe an item and never make it reachable.
pub(crate) const PASSIVE_ATTRS: [&str; 13] = [
    "derive",
    "allow",
    "warn",
    "deny",
    "expect",
    "doc",
    "inline",
    "must_use",
    "cfg",
    CFG_TEST_ATTR,
    "cfg_attr",
    "non_exhaustive",
    "repr",
];

/// Attributes of C# code that only describe an item.
const PASSIVE_CSHARP_ATTRS: [&str; 10] = [
    "Obsolete",
    "Serializable",
    "Flags",
    "SuppressMessage",
    "ExcludeFromCodeCoverage",
    "DebuggerDisplay",
    "MethodImpl",
    "Conditional",
    "NonSerialized",
    "CLSCompliant",
];

fn is_test_symbol(symbol: &Symbol) -> bool {
    // An item compiled only for tests is test code, though its uses in
    // `mod tests` are not indexed.
    symbol.attrs.iter().any(|a| {
        a == "test" || a.ends_with("::test") || a == CFG_TEST_ATTR || is_csharp_test_attribute(a)
    })
        || symbol
            .file
            .split('/')
            .any(|s| matches!(s, "tests" | "benches" | "examples"))
        || symbol.file.ends_with("build.rs")
        || (symbol.file.ends_with(".cs") && is_test_file(&symbol.file))
        || symbol.file.ends_with("_test.go")
        // A Kotest spec is a test whatever it is called, and so is any
        // Kotlin symbol of a test source set.
        || symbol.attrs.iter().any(|a| a == KOTEST_ATTR)
        || (symbol.file.ends_with(".kt") && is_test_file(&symbol.file))
}

/// A Kotlin member the language reaches by itself: one that overrides, which
/// the supertype's callers reach, and an operator, which an expression calls.
fn is_kotlin_dispatch(symbol: &Symbol) -> bool {
    symbol.file.ends_with(".kt")
        && symbol.kind == SymbolKind::Method
        && symbol
            .signature
            .split_whitespace()
            .any(|w| matches!(w, "override" | "operator"))
}

/// The functions the Go runtime calls: `main`, and each `init`.
fn is_go_entry_point(symbol: &Symbol) -> bool {
    symbol.file.ends_with(".go")
        && symbol.kind == SymbolKind::Function
        && matches!(symbol.name.as_str(), "main" | "init")
}

/// An exported Go name outside `package main` and outside an `internal`
/// folder is the package's API, which code outside the repository may use.
fn is_go_api(symbol: &Symbol, by_name: &HashMap<&str, &Symbol>) -> bool {
    if !symbol.file.ends_with(".go")
        || symbol.visibility != Visibility::Public
        || symbol.file.split('/').any(|d| d == "internal")
    {
        return false;
    }
    let mut current = symbol;
    while let Some(parent) = current
        .parent
        .as_deref()
        .and_then(|p| by_name.get(p).copied())
    {
        if parent.kind == SymbolKind::Module {
            return parent.signature != "package main";
        }
        current = parent;
    }
    false
}

/// What a C or C++ header declares for others: its API, which code outside
/// the repository may call. `DllMain` and the other entry points a loader
/// calls are never dead either.
fn is_c_api(symbol: &Symbol) -> bool {
    cw_core::Language::from_path(&symbol.file).is_c_family()
        && ((symbol.visibility == Visibility::Public && cw_parse::is_c_header(&symbol.file))
            || matches!(
                symbol.name.as_str(),
                "wmain" | "WinMain" | "wWinMain" | "DllMain"
            ))
}

/// A C# program's `Main`, which the runtime calls.
fn is_csharp_main(symbol: &Symbol) -> bool {
    symbol.file.ends_with(".cs")
        && symbol.name == "Main"
        && (symbol.kind == SymbolKind::Function
            || (symbol.kind == SymbolKind::Method
                && symbol.signature.split_whitespace().any(|w| w == "static")))
}

/// Symbols nothing refers to.
///
/// Reported: functions, methods, types, constants and statics with no incoming
/// call, reference or implementation edge. Skipped: entry points, tests,
/// trait items and trait-impl methods (reached by dynamic dispatch), enum and
/// struct members, and anything public in a library crate (it is API).
pub fn dead_code(index: &Index) -> Result<Vec<DeadSymbol>> {
    let symbols = index.symbols()?;
    let by_name: HashMap<&str, &Symbol> =
        symbols.iter().map(|s| (s.qualified.as_str(), s)).collect();
    let library_crates: HashSet<String> = index
        .crates()?
        .into_iter()
        .filter(|c| c.has_lib)
        .map(|c| c.name)
        .collect();
    let mut referenced: HashSet<String> = HashSet::new();
    let mut implements_trait: HashSet<String> = HashSet::new();
    for edge in index.edges()? {
        if DEPENDENCY_KINDS.contains(&edge.kind) {
            referenced.insert(edge.dst.clone());
        }
        if edge.kind == EdgeKind::Implements {
            implements_trait.insert(edge.src);
        }
    }
    // A type is alive when any of its methods is used.
    let mut used_parents: HashSet<&str> = HashSet::new();
    for symbol in &symbols {
        if referenced.contains(&symbol.qualified)
            && let Some(parent) = &symbol.parent
        {
            used_parents.insert(parent.as_str());
        }
    }

    let mut out = Vec::new();
    for symbol in &symbols {
        if matches!(
            symbol.kind,
            SymbolKind::Module | SymbolKind::Impl | SymbolKind::Macro
        ) || referenced.contains(&symbol.qualified)
            || used_parents.contains(symbol.qualified.as_str())
            || is_test_symbol(symbol)
            || (symbol.kind == SymbolKind::Function && symbol.name == "main")
            || is_csharp_main(symbol)
            || is_kotlin_entry(symbol)
            || is_kotlin_dispatch(symbol)
            || is_go_entry_point(symbol)
            // Generated code is nobody's to delete.
            || symbol.attrs.iter().any(|a| a == GENERATED_ATTR)
            || is_go_api(symbol, &by_name)
            || is_c_api(symbol)
        {
            continue;
        }
        let parent = symbol.parent.as_deref().and_then(|p| by_name.get(p));
        // Trait items and methods of types that implement a trait are reached
        // through the trait, which the index cannot follow. A trait item has
        // its trait's visibility, so a private trait's items are skipped too;
        // a private method of an implementing type is no trait item.
        if symbol.kind == SymbolKind::Method
            && parent.is_some_and(|p| {
                p.kind == SymbolKind::Trait
                    || (implements_trait.contains(&p.qualified)
                        && symbol.visibility == Visibility::Public)
            })
        {
            continue;
        }
        let krate = symbol.qualified.split("::").next().unwrap_or("");
        let exported = symbol.visibility == Visibility::Public && library_crates.contains(krate);
        if exported {
            continue;
        }
        let csharp = symbol.file.ends_with(".cs");
        let wiring: Vec<&String> = symbol
            .attrs
            .iter()
            .filter(|a| {
                if csharp {
                    !PASSIVE_CSHARP_ATTRS.contains(&a.as_str())
                } else {
                    !PASSIVE_ATTRS.contains(&a.as_str()) && a.as_str() != EXTENSION_ATTR
                }
            })
            .collect();
        let (certainty, reason) = if !wiring.is_empty() {
            let (open, close) = if csharp { ("[", "]") } else { ("#[", "]") };
            (
                Certainty::Possible,
                format!(
                    "no reference found, but `{open}{}{close}` may register it",
                    wiring[0]
                ),
            )
        } else if cw_core::Language::from_path(&symbol.file) != cw_core::Language::Rust {
            // Python, TypeScript, JavaScript, Java, Kotlin, C# and Go reach code through
            // reflection, decorators, frameworks and duck typing that a
            // static index cannot follow.
            (
                Certainty::Possible,
                "no static reference found; dynamic dispatch may still reach it".to_string(),
            )
        } else if symbol.visibility == Visibility::Private {
            (
                Certainty::Likely,
                "private and never referenced".to_string(),
            )
        } else {
            (
                Certainty::Possible,
                "never referenced inside the repository".to_string(),
            )
        };
        out.push(DeadSymbol {
            qualified: symbol.qualified.clone(),
            kind: symbol.kind.as_str().to_string(),
            file: symbol.file.clone(),
            line: symbol.start_line,
            lines: symbol.end_line.saturating_sub(symbol.start_line) + 1,
            certainty,
            reason,
        });
    }
    out.sort_by(|a, b| {
        b.certainty
            .cmp(&a.certainty)
            .then(b.lines.cmp(&a.lines))
            .then(a.qualified.cmp(&b.qualified))
    });
    Ok(out)
}

/// What is wrong with the note, as `Drift` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriftKind {
    /// A cited source file no longer exists.
    MissingSource,
    /// A cited source changed after the note was written.
    SourceChanged,
    /// The note names a path in backticks that is not in the repository.
    DeadPath,
    /// A wikilink points at no note.
    BrokenLink,
    /// What the note describes is gone from the repository, and the note
    /// is still in the vault.
    SubjectGone,
}

/// One way a note has drifted from the repository. `note` is the note, `detail` says what is missing or changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drift {
    pub note: String,
    pub kind: DriftKind,
    pub detail: String,
}

/// How much of the code the notes cover, and where they have drifted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocReport {
    pub drift: Vec<Drift>,
    /// Share of source files with symbol support that some note cites.
    pub coverage: f64,
    pub documented_files: usize,
    pub source_files: usize,
    /// Largest undocumented source files, biggest first.
    pub undocumented: Vec<String>,
}

/// The lines of a note's text that stand outside its fenced code blocks.
fn fenced_out(text: &str) -> impl Iterator<Item = &str> {
    let mut in_fence = false;
    text.lines().filter(move |line| {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            return false;
        }
        !in_fence
    })
}

/// The repository path a backticked span names, read from the repository
/// root as `gone::path_in` reads it: a leading `./` goes, and a span that
/// climbs out with `..` names none. An import specifier (`./util/text`) is
/// then no path of the repository unless its folder is one.
fn repo_path(span: &str) -> Option<&str> {
    let path = span.trim().trim_start_matches("./").trim_end_matches('/');
    (looks_like_path(path) && !path.split('/').any(|part| matches!(part, "." | "..")))
        .then_some(path)
}

/// Does a backticked span look like a repo path (`src/a.rs`, `crates/cw-core/`)?
fn looks_like_path(span: &str) -> bool {
    let span = span.trim();
    span.contains('/')
        && !span.contains(' ')
        && !span.contains("::")
        && !span.starts_with("http")
        && !span.starts_with('/')
        && !span.contains(['(', '<', '{', '[', '*', '$', '=', '|', '"'])
}

/// Where the documentation no longer matches the code.
pub fn doc_drift(root: &Path, index: &Index) -> Result<DocReport> {
    let vault = root.join(VAULT_DIR);
    let meta = VaultMeta::load(&vault)?;
    let registry = meta.registry()?;
    let files = index.files()?;
    let hashes: HashMap<&str, &str> = files
        .iter()
        .map(|f| (f.path.as_str(), f.hash.as_str()))
        .collect();
    let dirs: HashSet<&str> = files
        .iter()
        .flat_map(|f| {
            let mut out = Vec::new();
            let mut path = f.path.as_str();
            while let Some((dir, _)) = path.rsplit_once('/') {
                out.push(dir);
                path = dir;
            }
            out
        })
        .collect();

    let mut drift = Vec::new();
    let mut cited: HashSet<&str> = HashSet::new();
    for entry in meta.notes.values() {
        // One finding says it all for a note of something gone: each of
        // its sources and paths is missing for that one reason.
        if let Some(why) = entry.gone {
            drift.push(Drift {
                note: entry.path.clone(),
                kind: DriftKind::SubjectGone,
                detail: match why {
                    Gone::Pending => "what it describes is gone; it waits in the retire proposal for a decision",
                    Gone::History => "what it describes is gone; its owner keeps it as history",
                    Gone::Uncommitted => "what it describes is gone in a change that is not committed; it stays until the change is",
                    Gone::Unsaved => "what it describes is gone; it stays because git does not hold the note as it is",
                }
                .to_string(),
            });
            continue;
        }
        let text = std::fs::read_to_string(vault.join(&entry.path)).ok();
        for source in &entry.sources {
            cited.insert(source.path.as_str());
            match hashes.get(source.path.as_str()) {
                None => drift.push(Drift {
                    note: entry.path.clone(),
                    kind: DriftKind::MissingSource,
                    detail: format!("`{}` no longer exists", source.path),
                }),
                // Only human-owned notes can lag: generated ones are rewritten on sync.
                Some(hash) if *hash != source.hash => {
                    let state = lifecycle::state(entry, text.as_deref(), true);
                    if matches!(state, NoteState::HumanEditedStale) {
                        drift.push(Drift {
                            note: entry.path.clone(),
                            kind: DriftKind::SourceChanged,
                            detail: format!(
                                "`{}` changed since this note was last reviewed",
                                source.path
                            ),
                        });
                    }
                }
                Some(_) => {}
            }
        }
        let Some(text) = text else {
            continue;
        };
        let note = Note::parse(&text);
        for link in &note.links {
            if registry.resolve(&link.target, &entry.path).is_none() {
                drift.push(Drift {
                    note: entry.path.clone(),
                    kind: DriftKind::BrokenLink,
                    detail: format!("`[[{}]]` matches no note", link.target),
                });
            }
        }
        // What CodeWiki's own rules wrote in a note nobody edited says what
        // the comments in the source say: a path in it that is not in the
        // repository is an example there (`docs/adr`), and the next sync
        // writes it anew in any case. So such a note is checked only in the
        // sections an agent wrote (`Explained::sections`; the rules fill an
        // agent's section until one does), and one no agent explained not at
        // all.
        let generated = matches!(
            lifecycle::state(entry, Some(&text), false),
            NoteState::Generated
        );
        let bodies: Vec<&str> = match (&entry.explained, generated) {
            (_, false) => vec![text.as_str()],
            (None, true) => continue,
            (Some(explained), true) => note
                .sections
                .iter()
                .filter(|s| explained.sections.contains(&s.heading))
                .map(|s| s.body.as_str())
                .collect(),
        };
        let mut seen: HashSet<&str> = HashSet::new();
        for line in bodies.iter().flat_map(|body| fenced_out(body)) {
            for span in line.split('`').skip(1).step_by(2) {
                let Some(path) = repo_path(span) else {
                    continue;
                };
                // Only a path that starts at a folder or file of the
                // repository or the vault claims to be one of ours. A file of
                // another project (MUI's `Tab/Tab.js`) or an API route
                // (`releases/latest`) starts nowhere here.
                let first = path.split('/').next().unwrap_or(path);
                if (root.join(first).exists() || vault.join(first).exists())
                    && !hashes.contains_key(path)
                    && !dirs.contains(path)
                    // Ignored paths (the vault, build output) are not indexed
                    // but are real.
                    && !root.join(path).exists()
                    && !vault.join(path).exists()
                    && seen.insert(path)
                {
                    drift.push(Drift {
                        note: entry.path.clone(),
                        kind: DriftKind::DeadPath,
                        detail: format!("`{path}` is not in the repository"),
                    });
                }
            }
        }
    }
    drift.sort_by(|a, b| a.note.cmp(&b.note).then(a.detail.cmp(&b.detail)));

    let mut sources: Vec<&cw_core::FileRecord> = files
        .iter()
        .filter(|f| f.language.has_symbol_support())
        .filter(|f| {
            !f.path
                .split('/')
                .any(|s| matches!(s, "tests" | "benches" | "examples"))
        })
        .collect();
    let documented = sources
        .iter()
        .filter(|f| cited.contains(f.path.as_str()))
        .count();
    sources.retain(|f| !cited.contains(f.path.as_str()));
    sources.sort_by(|a, b| b.lines.cmp(&a.lines).then(a.path.cmp(&b.path)));
    let total = documented + sources.len();
    Ok(DocReport {
        drift,
        coverage: if total == 0 {
            1.0
        } else {
            documented as f64 / total as f64
        },
        documented_files: documented,
        source_files: total,
        undocumented: sources.iter().take(20).map(|f| f.path.clone()).collect(),
    })
}

/// One thing a detector found in a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    /// Stable detector id, for example `long-function`.
    pub detector: String,
    pub message: String,
    /// Points this finding takes off the file's score.
    pub penalty: u32,
}

/// The health of one source file: its score and the findings that lowered it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileHealth {
    pub path: String,
    /// 1 (worst) to 10 (best).
    pub score: u32,
    pub findings: Vec<Finding>,
}

const LONG_FILE_LINES: u32 = 600;
const VERY_LONG_FILE_LINES: u32 = 1200;
const LONG_FUNCTION_LINES: u32 = 80;
const VERY_LONG_FUNCTION_LINES: u32 = 160;
pub(crate) const MANY_METHODS: usize = 25;
const HIGH_FAN_OUT: usize = 15;
const MANY_PARAMETERS: usize = 7;
const WIDE_API: usize = 30;

/// Number of parameters in a function signature, not counting a receiver.
/// Counts top-level commas of the first parenthesised group, so generic
/// arguments and nested tuples do not inflate it.
fn parameter_count(signature: &str) -> usize {
    // A Go method names its receiver in a group of its own, before its name,
    // and a channel direction is no bracket.
    let go;
    let mut signature = signature;
    if let Some(rest) = signature.strip_prefix("func (") {
        let mut depth = 1usize;
        let after = rest.char_indices().find_map(|(i, c)| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(i + 1)
        });
        signature = after.map_or(signature, |at| &rest[at..]);
    }
    if signature.starts_with("func ") || signature.contains("<-") {
        go = signature.replace("<-", "  ");
        signature = &go;
    }
    let Some(open) = signature.find('(') else {
        return 0;
    };
    let mut depth = 0i32;
    let mut parts: Vec<String> = vec![String::new()];
    let mut previous = ' ';
    for c in signature[open..].chars() {
        let arrow = c == '>' && previous == '-';
        previous = c;
        match c {
            _ if arrow => {}
            '(' | '[' | '{' | '<' => {
                depth += 1;
                if depth == 1 {
                    continue;
                }
            }
            ')' | ']' | '}' | '>' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            ',' if depth == 1 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(part) = parts.last_mut() {
            part.push(c);
        }
    }
    parts
        .iter()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .filter(|p| {
            let name = p.trim_start_matches('&').trim_start_matches("mut ").trim();
            // The `this` of a C# extension method is its receiver.
            !(name == "self"
                || name == "cls"
                || name.starts_with("self:")
                || name.starts_with("this "))
        })
        .count()
}

/// Health score for every source file with symbol support, worst first.
pub fn file_health(index: &Index) -> Result<Vec<FileHealth>> {
    let symbols = index.symbols()?;
    let mut by_file: BTreeMap<&str, Vec<&Symbol>> = BTreeMap::new();
    let mut methods_of: HashMap<&str, usize> = HashMap::new();
    for symbol in &symbols {
        by_file
            .entry(symbol.file.as_str())
            .or_default()
            .push(symbol);
        if symbol.kind == SymbolKind::Method
            && let Some(parent) = &symbol.parent
        {
            *methods_of.entry(parent.as_str()).or_default() += 1;
        }
    }
    let file_of: HashMap<&str, &str> = symbols
        .iter()
        .map(|s| (s.qualified.as_str(), s.file.as_str()))
        .collect();
    let mut fan_out: HashMap<&str, HashSet<&str>> = HashMap::new();
    // The same without the edges matched by a bare name among several
    // candidates: one such guess (std's `Vec::retain` read as a sibling's
    // `retain`) is no proof that two files need each other.
    let mut firm_out: HashMap<&str, HashSet<&str>> = HashMap::new();
    // (file of a module, file of a module it declares with `mod`).
    let mut declares: HashSet<(&str, &str)> = HashSet::new();
    let edges = index.edges()?;
    for edge in &edges {
        let Some((src, dst)) = file_of
            .get(edge.src.as_str())
            .zip(file_of.get(edge.dst.as_str()))
            .filter(|(src, dst)| src != dst)
        else {
            continue;
        };
        if edge.kind == EdgeKind::Declares {
            declares.insert((src, dst));
        } else if DEPENDENCY_KINDS.contains(&edge.kind) {
            fan_out.entry(src).or_default().insert(dst);
            if edge.confidence > Confidence::Low {
                firm_out.entry(src).or_default().insert(dst);
            }
        }
    }
    let dead: HashMap<String, usize> = dead_code(index)?
        .into_iter()
        .filter(|d| d.certainty == Certainty::Likely)
        .fold(HashMap::new(), |mut acc, d| {
            *acc.entry(d.file).or_default() += 1;
            acc
        });

    let mut out = Vec::new();
    for file in index.files()? {
        if !file.language.has_symbol_support() {
            continue;
        }
        let items = by_file
            .get(file.path.as_str())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut findings = Vec::new();
        let mut add = |detector: &str, penalty: u32, message: String| {
            findings.push(Finding {
                detector: detector.to_string(),
                message,
                penalty,
            });
        };

        if file.lines >= VERY_LONG_FILE_LINES {
            add(
                "long-file",
                2,
                format!("{} lines; hard to hold in mind at once", file.lines),
            );
        } else if file.lines >= LONG_FILE_LINES {
            add("long-file", 1, format!("{} lines", file.lines));
        }

        let mut longest: Vec<(&str, u32)> = items
            .iter()
            .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
            .map(|s| (s.name.as_str(), s.end_line.saturating_sub(s.start_line) + 1))
            .filter(|(_, lines)| *lines >= LONG_FUNCTION_LINES)
            .collect();
        longest.sort_by_key(|entry| std::cmp::Reverse(entry.1));
        if let Some((name, lines)) = longest.first() {
            let penalty = if *lines >= VERY_LONG_FUNCTION_LINES {
                2
            } else {
                1
            };
            let more = if longest.len() > 1 {
                format!(", and {} more long functions", longest.len() - 1)
            } else {
                String::new()
            };
            add(
                "long-function",
                penalty,
                format!("`{name}` is {lines} lines{more}"),
            );
        }

        if let Some((name, count)) = items
            .iter()
            .filter(|s| s.kind.is_type())
            .map(|s| {
                (
                    s.name.as_str(),
                    methods_of.get(s.qualified.as_str()).copied().unwrap_or(0),
                )
            })
            .filter(|(_, count)| *count >= MANY_METHODS)
            .max_by_key(|(_, count)| *count)
        {
            add(
                "large-type",
                1,
                format!("`{name}` has {count} methods; it may hold several responsibilities"),
            );
        }

        let reach = fan_out
            .get(file.path.as_str())
            .map(HashSet::len)
            .unwrap_or(0);
        if reach >= HIGH_FAN_OUT {
            add("high-fan-out", 1, format!("depends on {reach} other files"));
        }

        // Two files that need each other cannot be understood, tested or
        // moved one at a time. A module and the one that declares it are the
        // exception: `lib.rs` declares `mod api;` and `api.rs` uses
        // `crate::State`, and neither is meant to move without the other.
        let path = file.path.as_str();
        let mut mutual: Vec<&str> = firm_out
            .get(path)
            .into_iter()
            .flatten()
            .copied()
            .filter(|other| firm_out.get(other).is_some_and(|back| back.contains(path)))
            .filter(|other| {
                !declares.contains(&(path, *other)) && !declares.contains(&(*other, path))
            })
            .collect();
        mutual.sort_unstable();
        if let Some(first) = mutual.first() {
            let more = if mutual.len() > 1 {
                format!(" and {} more", mutual.len() - 1)
            } else {
                String::new()
            };
            add(
                "mutual-dependency",
                1,
                format!("depends on `{first}`{more}, which depends back on it"),
            );
        }

        if let Some((name, count)) = items
            .iter()
            .filter(|s| matches!(s.kind, SymbolKind::Function | SymbolKind::Method))
            .map(|s| (s.name.as_str(), parameter_count(&s.signature)))
            .filter(|(_, count)| *count >= MANY_PARAMETERS)
            .max_by_key(|(_, count)| *count)
        {
            add(
                "many-parameters",
                1,
                format!("`{name}` takes {count} parameters; consider grouping them"),
            );
        }

        let public: Vec<&&Symbol> = items
            .iter()
            .filter(|s| s.visibility == Visibility::Public && s.kind != SymbolKind::Module)
            .filter(|s| s.kind != SymbolKind::Method || !s.doc.is_empty() || s.name != "new")
            .collect();
        let undocumented = public.iter().filter(|s| s.doc.is_empty()).count();
        if public.len() >= 4 && undocumented * 2 > public.len() {
            add(
                "undocumented-api",
                1,
                format!(
                    "{undocumented} of {} public items have no doc comment",
                    public.len()
                ),
            );
        }

        if public.len() >= WIDE_API {
            add(
                "wide-api",
                1,
                format!(
                    "{} public items; a narrower surface is easier to keep stable",
                    public.len()
                ),
            );
        }

        if let Some(count) = dead.get(&file.path) {
            add(
                "dead-code",
                1,
                format!("{count} private items are never referenced"),
            );
        }

        let penalty: u32 = findings.iter().map(|f| f.penalty).sum();
        out.push(FileHealth {
            path: file.path,
            score: 10u32.saturating_sub(penalty).max(1),
            findings,
        });
    }
    out.sort_by(|a, b| a.score.cmp(&b.score).then(a.path.cmp(&b.path)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_parameters_without_receivers_or_nested_commas() {
        for (signature, expected) in [
            ("pub fn f()", 0),
            ("fn f(&self)", 0),
            ("fn f(&mut self, a: u8)", 1),
            ("fn f(self: Box<Self>, a: u8, b: u8)", 2),
            ("fn f(a: HashMap<String, u8>, b: (u8, u8), c: [u8; 2])", 3),
            ("fn f<T: Into<String>>(a: T, b: impl Fn(u8, u8) -> u8,)", 2),
            ("def f(self, a, b=(1, 2))", 2),
            ("public static string Cut(this string s, int n)", 1),
            (
                "public Task<Map<string, int>> Load<T>(Dictionary<string, T> by)",
                1,
            ),
            ("struct S", 0),
            ("func (s *Store) Get(key string, n int) (Item, error)", 2),
            ("func Map[T, U any](xs []T, f func(T) U) []U", 2),
            ("func New() *Store", 0),
            (
                "func Send(out chan<- int, in <-chan string, rest ...int)",
                3,
            ),
            ("Read(key string) (Item, error)", 1),
        ] {
            assert_eq!(parameter_count(signature), expected, "{signature}");
        }
    }

    #[test]
    fn recognises_repo_paths_in_backticks() {
        for yes in ["src/lib.rs", "crates/cw-core/", "a/b"] {
            assert!(looks_like_path(yes), "{yes}");
        }
        for no in [
            "cw_core::hash",
            "fn f(a/b)",
            "https://x/y",
            "/v1/health",
            "a / b",
            "Vec<a/b>",
            "x=a/b",
            "Agent[/ws/agent]",
            "\"a/b\"",
        ] {
            assert!(!looks_like_path(no), "{no}");
        }
    }

    #[test]
    fn reads_a_span_from_the_repository_root() {
        assert_eq!(repo_path("crates/cw-core/"), Some("crates/cw-core"));
        assert_eq!(repo_path("./crates/old.rs"), Some("crates/old.rs"));
        assert_eq!(repo_path("./util/text"), Some("util/text"));
        // A file beside the importer, or one a level up, is no path of ours.
        for no in [
            "./text.ts",
            "./src/",
            "../outside/a.rs",
            "a/../b",
            "\"./util/text\"",
        ] {
            assert_eq!(repo_path(no), None, "{no}");
        }
    }

    #[test]
    fn skips_the_fenced_lines_of_a_note() {
        let text = "a `x/y`\n```rust\nlet p = \"x/z\";\n```\nb\n";
        assert_eq!(fenced_out(text).collect::<Vec<_>>(), ["a `x/y`", "b"]);
    }
}
