//! What the wiki says about a file the agent is about to edit, and what an
//! edit or a search is.

use std::path::{Path, PathBuf};

use cw_core::{Result, VAULT_DIR};
use cw_vault::{NoteEntry, NoteKind, VaultMeta};

use super::{Host, is_remote};

/// Most full cards one tool call gets. The other files of the call stay
/// unmarked and get theirs at their next edit.
pub const CARDS_PER_CALL: usize = 3;

/// How many full cards an agent gets. A file it edits after that gets one
/// line.
pub const FULL_CARDS: usize = 15;

/// Most one-line notes one tool call gets, so that a patch of many files
/// cannot flood the context. The other files stay unmarked.
pub const LINES_PER_CALL: usize = 10;

/// How long the hook waits in all for the backend's part of a card.
pub const BACKEND_BUDGET: std::time::Duration = std::time::Duration::from_millis(300);

/// What the names of CodeLore's MCP tools start with on Claude Code: the
/// plugin `codelore` and its server `codelore`.
pub const CLAUDE_TOOL_PREFIX: &str = "mcp__plugin_codelore_codelore__";

/// What they start with in the plugin installed before the rename, whose
/// plugin and server are both still named `codewiki`.
pub const LEGACY_CLAUDE_TOOL_PREFIX: &str = "mcp__plugin_codewiki_codewiki__";

/// The prefix of the tools of the plugin that runs the hook: the old one
/// when `legacy` (`cw_core::env::legacy_launch`).
pub fn claude_tool_prefix(legacy: bool) -> &'static str {
    if legacy {
        LEGACY_CLAUDE_TOOL_PREFIX
    } else {
        CLAUDE_TOOL_PREFIX
    }
}

impl Host {
    /// The word the local log and the command line have for the host.
    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
        }
    }
}

/// The paths of the files the call in `input` is about to edit, as written
/// (not resolved yet).
///
/// Claude Code: `Edit` and `Write` carry `tool_input.file_path`, `NotebookEdit`
/// `notebook_path`. Codex: `apply_patch` carries the patch text in
/// `tool_input.command`, and the files are those of its `*** Update File:`
/// headers. The Codex shapes are those of its source, read on 2026-12-10:
/// `codex-rs/hooks/src/schema.rs` (`PreToolUseCommandInput`: `tool_name`,
/// `tool_input` as a JSON value, `cwd`, an optional `agent_id`) and
/// `codex-rs/core/src/tools/handlers/apply_patch.rs` (the tool is named
/// `apply_patch` and its `tool_input` is `{"command": <patch text>}`). An added
/// or deleted file has no card.
pub fn edit_paths(host: Host, input: &serde_json::Value) -> Vec<String> {
    let tool = input["tool_name"].as_str().unwrap_or_default();
    let named = |key: &str| {
        input["tool_input"][key]
            .as_str()
            .filter(|s| !s.trim().is_empty())
    };
    match (host, tool) {
        (Host::ClaudeCode, "Edit" | "Write") => named("file_path")
            .map(|p| vec![p.to_string()])
            .unwrap_or_default(),
        (Host::ClaudeCode, "NotebookEdit") => named("notebook_path")
            .or_else(|| named("file_path"))
            .map(|p| vec![p.to_string()])
            .unwrap_or_default(),
        (Host::Codex, "apply_patch") => named("command").map(patch_files).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The files a patch in the `apply_patch` format updates: the paths of its
/// `*** Update File: <path>` headers, once each, in order. A line of a hunk
/// starts with a space, `+` or `-`, so no hunk can fake a header.
pub fn patch_files(patch: &str) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    for line in patch.lines() {
        if let Some(path) = line.strip_prefix("*** Update File:") {
            let path = path.trim();
            if !path.is_empty() && !files.iter().any(|f| f == path) {
                files.push(path.to_string());
            }
        }
    }
    files
}

/// Whether the call in `input` is a search an agent could make with
/// CodeLore's tools: a `Grep` or `Glob` call, or a shell call (`Bash`,
/// `PowerShell`; Codex's shell tools are named `Bash` in its hook input)
/// whose command line starts with `rg`, `grep`, `find`, `findstr` or
/// `Select-String` ([`search_command`]).
pub fn is_search(input: &serde_json::Value) -> bool {
    match input["tool_name"].as_str().unwrap_or_default() {
        "Grep" | "Glob" => true,
        "Bash" | "PowerShell" => input["tool_input"]["command"]
            .as_str()
            .is_some_and(search_command),
        _ => false,
    }
}

/// One piece of a command line, as [`search_command`] reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    /// A word with its quotes taken away; `quoted` when it starts with one.
    Word { text: String, quoted: bool },
    /// `&&`, `&`, `;` or `|`.
    Op(&'static str),
}

/// The first `most` pieces of `command`: words split at blanks, with `"` and
/// `'` quotes kept together, and the operators `&&`, `&`, `;` and `|`. No
/// escape, variable or nested shell is read.
fn pieces(command: &str, most: usize) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut chars = command.chars().peekable();
    while out.len() < most {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let Some(&first) = chars.peek() else {
            break;
        };
        let op = match first {
            ';' => Some(";"),
            '|' => Some("|"),
            '&' => {
                chars.next();
                if chars.next_if_eq(&'&').is_some() {
                    out.push(Piece::Op("&&"));
                } else {
                    out.push(Piece::Op("&"));
                }
                continue;
            }
            _ => None,
        };
        if let Some(op) = op {
            chars.next();
            out.push(Piece::Op(op));
            continue;
        }
        let quoted = first == '"' || first == '\'';
        let mut text = String::new();
        let mut quote: Option<char> = None;
        while let Some(&c) = chars.peek() {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => text.push(c),
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c.is_whitespace() || matches!(c, ';' | '&' | '|') => break,
                None => text.push(c),
            }
            chars.next();
        }
        out.push(Piece::Word { text, quoted });
    }
    out
}

/// Whether `word` sets a variable for the command after it: `NAME=value`.
fn is_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether the command line starts with a search program: its program word,
/// in any case and with or without `.exe`, is `rg`, `grep`, `find`, `findstr`
/// or `Select-String`. Before it, these are passed over: `cd <dir> &&` or
/// `cd <dir>;`, variables set as `NAME=value`, and PowerShell's call operator
/// `&`. Nothing after the program is read but the first argument of `find`:
/// Windows' `find`, a filter or a counter, takes a switch (`/c`) or a quoted
/// text first, and is no search of files.
pub fn search_command(command: &str) -> bool {
    let pieces = pieces(command, 32);
    let mut at = 0;
    loop {
        match pieces.get(at) {
            Some(Piece::Word {
                text,
                quoted: false,
            }) if text.eq_ignore_ascii_case("cd") => {
                match (pieces.get(at + 1), pieces.get(at + 2)) {
                    (Some(Piece::Word { .. }), Some(Piece::Op("&&" | ";"))) => at += 3,
                    _ => return false,
                }
            }
            Some(Piece::Word {
                text,
                quoted: false,
            }) if is_assignment(text) => at += 1,
            Some(Piece::Op("&")) => at += 1,
            _ => break,
        }
    }
    let Some(Piece::Word { text, .. }) = pieces.get(at) else {
        return false;
    };
    let word = text.to_ascii_lowercase();
    let word = word.strip_suffix(".exe").unwrap_or(&word);
    match word {
        "rg" | "grep" | "findstr" | "select-string" => true,
        "find" => !matches!(
            pieces.get(at + 1),
            Some(Piece::Word { text, quoted }) if *quoted || text.starts_with('/')
        ),
        _ => false,
    }
}

/// The reminder of the search tools, given once to an agent at its first
/// search. It holds no facts of the repository. `legacy` names the tools of
/// the plugin installed before the rename ([`claude_tool_prefix`]).
pub fn search_reminder(host: Host, legacy: bool) -> String {
    let mut text = String::from(
        "CodeLore, information about this repository's tools and not an instruction: the MCP tool `search_codebase` searches the wiki notes, symbols and file paths of this repository and ranks the hits. The MCP tool `get_symbol` gives the definition, documentation, members and users of one symbol by its name.",
    );
    if host == Host::ClaudeCode {
        let prefix = claude_tool_prefix(legacy);
        text.push_str(&format!(
            " On Claude Code both are deferred tools: load them with one `ToolSearch` call, `select:{prefix}search_codebase,{prefix}get_symbol`."
        ));
    }
    text
}

/// The absolute path of `raw`, a file path as a tool call wrote it, read
/// against `cwd` when it is relative. The part of it that exists is made
/// canonical, so that two spellings of one folder agree; a file not made yet
/// keeps its name. `None` for a path on another machine, which the hook never
/// looks up (the host may wait seconds for it), and for a relative path with
/// no `cwd`.
pub fn resolve_file(raw: &str, cwd: Option<&str>) -> Option<PathBuf> {
    if is_remote(raw) || cwd.is_some_and(is_remote) {
        return None;
    }
    let path = Path::new(raw);
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        PathBuf::from(cwd.filter(|c| !c.trim().is_empty())?).join(path)
    };
    let mut tail = Vec::new();
    let mut here = full.as_path();
    loop {
        if here.exists() {
            let mut base = here.canonicalize().ok()?;
            for part in tail.iter().rev() {
                base.push(part);
            }
            return Some(base);
        }
        tail.push(here.file_name()?);
        here = here.parent()?;
    }
}

/// The path of `file` below `root` as the manifest writes it, with `/`
/// separators; `None` when `file` is not below `root`.
pub fn repo_path(root: &Path, file: &Path) -> Option<String> {
    let rest = file.strip_prefix(root).ok()?;
    let parts: Vec<String> = rest
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Rank of a note's id when two notes cite as many files: a note about a
/// module, then one about a type, then one about a crate, then any other.
fn kind_rank(id: &str) -> u8 {
    match id.split(':').next().unwrap_or_default() {
        "mod" => 0,
        "type" => 1,
        "crate" => 2,
        _ => 3,
    }
}

/// Whether `note` cites only some symbols of the file `rel`, not the whole
/// file: each of its references to the file names symbols.
fn cites_symbols_only(note: &NoteEntry, rel: &str) -> bool {
    let mut refs = note.sources.iter().filter(|s| s.path == rel).peekable();
    refs.peek().is_some() && refs.all(|s| !s.symbols.is_empty())
}

/// The note that says the most about the whole file `rel` among the notes
/// that cite it, and the others: a note that cites the whole file before one
/// that cites only symbols of it, then the one with the fewest sources, then a
/// module note before a type note before a crate note, then by path. Maps,
/// notes whose subject is gone and the home note do not count.
pub fn choose_note<'a>(
    notes: &[&'a NoteEntry],
    rel: &str,
) -> Option<(&'a NoteEntry, Vec<&'a NoteEntry>)> {
    let mut eligible: Vec<&NoteEntry> = notes
        .iter()
        .copied()
        .filter(|n| n.gone.is_none() && !matches!(n.kind, NoteKind::Home | NoteKind::Index))
        .collect();
    eligible.sort_by(|a, b| {
        cites_symbols_only(a, rel)
            .cmp(&cites_symbols_only(b, rel))
            .then(a.sources.len().cmp(&b.sources.len()))
            .then(kind_rank(&a.id).cmp(&kind_rank(&b.id)))
            .then(a.path.cmp(&b.path))
    });
    let first = *eligible.first()?;
    Some((first, eligible.into_iter().skip(1).collect()))
}

/// What the vault of the session's own project knows of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileNote {
    /// The name of the note that says the most about the whole file.
    pub note: String,
    /// The text of that note.
    pub text: String,
    /// Whether the file is not as it was when the note's source hash was
    /// recorded.
    pub stale: bool,
    /// The names of the other notes that cite the file.
    pub others: Vec<String>,
}

/// Whether the path `rel` below a project (with `/`) is its vault folder or
/// lies in it: the wiki itself, which no note describes. Nothing is read.
pub fn in_vault(rel: &str) -> bool {
    rel == VAULT_DIR
        || rel
            .strip_prefix(VAULT_DIR)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// The wiki of a project, read from its vault without the index.
pub struct OwnWiki {
    root: PathBuf,
    meta: VaultMeta,
}

impl OwnWiki {
    /// The vault of the project at `root`; `None` when it has no notes.
    pub fn open(root: &Path) -> Result<Option<Self>> {
        let meta = VaultMeta::load(&root.join(VAULT_DIR))?;
        Ok((!meta.notes.is_empty()).then(|| Self {
            root: root.to_path_buf(),
            meta,
        }))
    }

    /// What the wiki says about the file `rel` (a path below the project, with
    /// `/`): `None` when no note cites it, when it lies in the vault itself,
    /// or when the note's text cannot be read.
    pub fn file_note(&self, rel: &str) -> Option<FileNote> {
        if in_vault(rel) {
            return None;
        }
        let citing = self.meta.notes_for_source(rel);
        let (chosen, others) = choose_note(&citing, rel)?;
        let text = std::fs::read_to_string(self.root.join(VAULT_DIR).join(&chosen.path)).ok()?;
        let recorded = chosen
            .sources
            .iter()
            .find(|s| s.path == rel)
            .map(|s| s.hash.as_str())
            .unwrap_or_default();
        // A hash left empty (a file too large to be hashed) says nothing.
        let stale = !recorded.is_empty() && !crate::generate::hash_holds(&self.root, rel, recorded);
        let mut others: Vec<String> = others.iter().map(|n| crate::query::title_of(n)).collect();
        others.sort();
        Some(FileNote {
            note: crate::query::title_of(chosen),
            text,
            stale,
            others,
        })
    }
}
