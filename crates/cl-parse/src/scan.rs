//! Walk a repository and produce every fact the index needs.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use cl_core::{
    Edge, Error, FileRecord, Language, Result, Symbol, SymbolKind, VAULT_DIR, Visibility,
    source_hash,
};
use ignore::WalkBuilder;
use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::actions::{MAX_WORKFLOW_BYTES, Workflow, parse_workflow, too_large};
use crate::c::{CInput, parse_c};
use crate::cfamily::{CPlan, merge as merge_c_family};
use crate::csharp::parse_csharp;
use crate::go::{package_name, parse_go};
use crate::gomod::parse_go_mod;
use crate::java::parse_java;
use crate::jsbuild::JsRepo;
use crate::kotlin::parse_kotlin;
use crate::lang::{GoBuild, link_imports, nuget_ids, resolve_ts_import, ts_module};
use crate::pyroots::PythonRoots;
use crate::python::parse_python;
#[cfg(test)]
use crate::resolve::Resolved;
use crate::resolve::{ExternalUse, Resolver};
use crate::rust::{ParsedFile, parse_rust};
use crate::typescript::parse_typescript_with;
use crate::workspace::{CrateInfo, module_path, parse_manifest};

/// Files larger than this are recorded but not read as source.
const MAX_SOURCE_BYTES: u64 = 1_500_000;

/// Directories never worth indexing, on top of what `.gitignore` excludes.
const SKIP_DIRS: [&str; 6] = [
    ".git",
    ".idea",
    ".vscode",
    "target",
    "node_modules",
    ".venv",
];

#[cfg(test)]
thread_local! {
    /// Tests: `scan_repo` resolves a second time, visiting every glob target,
    /// and says where the edges differ.
    pub(crate) static COMPARE_WITH_FULL_GLOBS: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

#[derive(Debug, Default)]
pub struct RepoFacts {
    pub crates: Vec<CrateInfo>,
    pub files: Vec<FileRecord>,
    pub symbols: Vec<Symbol>,
    pub edges: Vec<Edge>,
    pub external_uses: Vec<ExternalUse>,
    /// Files whose syntax tree contained errors; their facts may be partial.
    pub files_with_errors: Vec<String>,
    /// The GitHub Actions workflow files, sorted by path.
    pub workflows: Vec<WorkflowFile>,
}

/// A workflow file directly in `.github/workflows`, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowFile {
    /// Repo-relative path with forward slashes.
    pub path: String,
    pub workflow: Workflow,
}

/// Whether `path` is a `.yml` or `.yaml` file directly in `.github/workflows`.
fn is_workflow_path(path: &str) -> bool {
    path.strip_prefix(".github/workflows/").is_some_and(|name| {
        !name.contains('/') && (name.ends_with(".yml") || name.ends_with(".yaml"))
    })
}

/// Read the workflow files among `paths`, sorted by path. A file that is not
/// text or cannot be read gets an entry with a problem.
fn read_workflows(root: &Path, paths: &[String]) -> Vec<WorkflowFile> {
    let mut found: Vec<WorkflowFile> = paths
        .iter()
        .filter(|path| is_workflow_path(path))
        .filter_map(|path| {
            let full = root.join(path);
            // A file over twice the limit is over it even with every line
            // ending counted as one byte, so it is not read; a smaller one is
            // read and measured on its bytes below.
            let too_big = std::fs::metadata(&full)
                .is_ok_and(|meta| meta.len() > 2 * MAX_WORKFLOW_BYTES as u64);
            let workflow = if too_big {
                too_large()
            } else {
                match std::fs::read(&full) {
                    // The size, with every `\r\n` as one byte, is judged
                    // before the text is decoded, so one file gets one
                    // sentence in every line ending.
                    Ok(bytes) if counted_size(&bytes) > MAX_WORKFLOW_BYTES => too_large(),
                    Ok(bytes) => match String::from_utf8(bytes) {
                        Ok(text) => parse_workflow(&text),
                        Err(_) => problem_of("The file is not UTF-8 text."),
                    },
                    Err(e) if is_gone(&full, &e) => {
                        left_the_scan(path);
                        return None;
                    }
                    Err(_) => problem_of("The file could not be read."),
                }
            };
            Some(WorkflowFile {
                path: path.clone(),
                workflow,
            })
        })
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// Note that a listed file was gone when the scan came to read it. The
/// listing is older than the read by up to minutes on a big repository, so a
/// file deleted meanwhile is a deleted file, not a failed scan.
fn left_the_scan(path: &str) {
    log::info!("{path} was removed while the repository was scanned; it is left out");
}

/// Whether reading the listed file at `full` failed with `error` because the
/// file is no longer there: it was deleted, or a folder took its name (a
/// module that became a folder of modules), which Windows reports as "access
/// is denied". Nothing else counts: a file that is locked for a moment must
/// still fail the scan, or its wiki notes would be retired.
fn is_gone(full: &Path, error: &std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound || full.is_dir()
}

/// The size of `bytes` with every `\r\n` counted as one byte.
fn counted_size(bytes: &[u8]) -> usize {
    bytes.len() - bytes.windows(2).filter(|pair| pair == b"\r\n").count()
}

fn problem_of(reason: &str) -> Workflow {
    Workflow {
        problem: Some(reason.into()),
        ..Workflow::default()
    }
}

/// Repo-relative path with forward slashes.
fn relative(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    let s = rel.to_str()?.replace('\\', "/");
    (!s.is_empty()).then_some(s)
}

/// The file that names what CodeLore leaves out of a repository, written
/// like a `.gitignore`.
const IGNORE_FILE: &str = ".codeloreignore";

/// The name [`IGNORE_FILE`] had when CodeLore was called CodeWiki. A
/// repository may still have one, at its root or in a folder; it is read as
/// well, and where both name a path, `.codeloreignore` wins. A later release
/// removes it.
const LEGACY_IGNORE_FILE: &str = ".codewikiignore";

/// Every ignore file, the legacy one first so that the new one takes
/// precedence over it.
const IGNORE_FILES: [&str; 2] = [LEGACY_IGNORE_FILE, IGNORE_FILE];

/// What [`list_files`] never lists, told from a repo-relative path alone,
/// without a walk: the vault, a folder of [`SKIP_DIRS`], a `.git` link, and
/// what the `.codeloreignore` (or legacy `.codewikiignore`) at the root
/// names. A change to such a path
/// cannot change the wiki.
///
/// It is not the whole of what the walk leaves out: `.gitignore`, a
/// `.codeloreignore` in a folder below the root, Go's `vendor` and a linked
/// worktree are not asked. A path this does not cover may therefore still be left out, so a
/// caller that takes "not covered" for "may matter" errs on the safe side
/// only.
pub struct Unlisted {
    ignore: Option<Gitignore>,
}

impl Unlisted {
    /// The rules of the repository at `root`, from its `.codeloreignore`
    /// and its legacy `.codewikiignore`. A file that is missing or cannot be
    /// read covers nothing.
    pub fn read(root: &Path) -> Self {
        let files: Vec<PathBuf> = IGNORE_FILES
            .iter()
            .map(|name| root.join(name))
            .filter(|file| file.is_file())
            .collect();
        let ignore = (!files.is_empty())
            .then(|| {
                let mut builder = GitignoreBuilder::new(root);
                // A line that is no pattern is skipped, as the walk skips it.
                for file in &files {
                    let _ = builder.add(file);
                }
                builder.build().ok()
            })
            .flatten();
        Self { ignore }
    }

    /// Whether the walk never lists the file at the repo-relative `path`,
    /// written with forward slashes. The file need not exist: a path a
    /// commit deleted is judged like any other.
    pub fn covers(&self, path: &str) -> bool {
        let mut parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let Some(name) = parts.pop() else {
            return false;
        };
        name == ".git"
            || parts.first() == Some(&VAULT_DIR)
            || parts.iter().any(|dir| SKIP_DIRS.contains(dir))
            || self
                .ignore
                .as_ref()
                .is_some_and(|ignore| ignore.matched_path_or_any_parents(path, false).is_ignore())
    }
}

/// The git directory that the file `.git` in `dir` names: `dir` is a linked
/// worktree or a submodule. `None` for a plain folder and a main checkout.
fn named_git_dir(dir: &Path) -> Option<PathBuf> {
    let link = dir.join(".git");
    if !link.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(&link).ok()?;
    // A relative path is read against the folder.
    Some(dir.join(text.trim().strip_prefix("gitdir:")?.trim()))
}

/// The git directory that the worktree with `git_dir` shares with its
/// repository. `None` for a submodule, whose git directory is its own.
fn shared_git_dir(git_dir: &Path) -> Option<PathBuf> {
    let named = std::fs::read_to_string(git_dir.join("commondir")).ok()?;
    git_dir.join(named.trim()).canonicalize().ok()
}

/// Whether `dir`, a folder below `root`, is a linked git worktree of code
/// that is read already: a second checkout, which a coding agent often puts
/// inside the first (`.claude/worktrees/`). That is so when the repository's
/// main checkout is in `root` or holds it, or when `root` is a worktree of
/// the same repository. A worktree of a repository that is elsewhere is the
/// only copy here and stays listed, and so are the worktrees beside a bare
/// repository, which has no checkout, and a submodule. A worktree whose git
/// directory is gone is told by its place in the main checkout's.
///
/// `root` is a canonical path.
fn is_second_checkout(root: &Path, dir: &Path) -> bool {
    let Some(git_dir) = named_git_dir(dir) else {
        return false;
    };
    if !git_dir.is_dir() {
        let named = git_dir.to_string_lossy().replace('\\', "/");
        return named
            .rsplit_once('/')
            .is_some_and(|(parent, _)| parent.ends_with(".git/worktrees"));
    }
    let Some(shared) = shared_git_dir(&git_dir) else {
        return false;
    };
    let main = shared
        .parent()
        .filter(|_| shared.file_name().is_some_and(|name| name == ".git"));
    main.is_some_and(|main| main.starts_with(root) || root.starts_with(main))
        || named_git_dir(root).and_then(|own| shared_git_dir(&own)) == Some(shared)
}

/// List indexable files under `root`, sorted, honoring `.gitignore`. A linked
/// worktree of the same code below `root` is left out
/// ([`is_second_checkout`]).
pub fn list_files(root: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut walker = WalkBuilder::new(root);
    walker.hidden(false).require_git(false);
    // A later name takes precedence over an earlier one.
    for name in IGNORE_FILES {
        walker.add_custom_ignore_filename(name);
    }
    let whole = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let walker = walker
        .filter_entry(move |e| {
            let name = e.file_name().to_string_lossy();
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            // Go's `vendor` folder is a copy of the dependencies, which
            // `go mod vendor` describes in `modules.txt`.
            let vendored = is_dir && name == "vendor" && e.path().join("modules.txt").is_file();
            // In a linked worktree and in a submodule `.git` is a file that
            // points at the git directory: it is git's, like the folder.
            let git_link = !is_dir && name == ".git";
            // `root` itself may be a worktree, and is what was asked for.
            let copy = is_dir && e.depth() > 0 && is_second_checkout(&whole, e.path());
            !(is_dir
                && (SKIP_DIRS.contains(&name.as_ref()) || (e.depth() == 1 && name == VAULT_DIR)))
                && !vendored
                && !git_link
                && !copy
        })
        .build();
    for entry in walker {
        let entry = entry.map_err(|e| Error::external("walking the repository", e))?;
        if entry.file_type().is_some_and(|t| t.is_file())
            && let Some(rel) = relative(root, entry.path())
        {
            out.push(rel);
        }
    }
    out.sort();
    Ok(out)
}

/// Leading `//!` documentation of a file.
fn inner_doc(source: &str) -> String {
    source
        .lines()
        .map(str::trim)
        .skip_while(|l| l.is_empty())
        .take_while(|l| l.starts_with("//!"))
        .map(|l| l[3..].strip_prefix(' ').unwrap_or(&l[3..]))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// The parts of a C# partial type are one symbol. The part that says most
/// about it stands for it: the one with the documentation comment, then the
/// one that lists the base types. What another part carries, its attributes
/// and a comment the first lacks, is added.
fn merge_partial(first: &mut Symbol, part: &Symbol) {
    if !part.kind.is_type() {
        return;
    }
    let says = |s: &Symbol| (!s.doc.is_empty(), s.signature.len());
    let mut attrs = first.attrs.clone();
    for attr in &part.attrs {
        if !attrs.contains(attr) {
            attrs.push(attr.clone());
        }
    }
    if says(part) > says(first) {
        let doc = if part.doc.is_empty() {
            first.doc.clone()
        } else {
            part.doc.clone()
        };
        *first = part.clone();
        first.doc = doc;
    } else if first.doc.is_empty() {
        first.doc.clone_from(&part.doc);
    }
    first.attrs = attrs;
}

/// Whether `qualified` is new, and if so, note that its symbol goes at `at`.
fn first_seen(seen: &mut HashMap<String, usize>, qualified: &str, at: usize) -> bool {
    match seen.entry(qualified.to_string()) {
        std::collections::hash_map::Entry::Occupied(_) => false,
        std::collections::hash_map::Entry::Vacant(slot) => {
            slot.insert(at);
            true
        }
    }
}

/// The parts of a Go package are one module. The file that stands for it is
/// the first one that is not a test file, and its documentation is the first
/// comment any file of the package has above its `package` clause.
fn merge_package(symbols: &mut [Symbol], at: usize, part: &Symbol) {
    let first = &mut symbols[at];
    if first.file.ends_with("_test.go") && !part.file.ends_with("_test.go") {
        let doc = if part.doc.is_empty() {
            first.doc.clone()
        } else {
            part.doc.clone()
        };
        *first = part.clone();
        first.doc = doc;
    } else if first.doc.is_empty() {
        first.doc.clone_from(&part.doc);
    }
}

/// Scan the whole repository at `root`.
pub fn scan_repo(root: &Path) -> Result<RepoFacts> {
    let paths = list_files(root)?;
    scan_listed(root, &paths)
}

/// Scan the files `paths` names, as the repository at `root` has them now.
fn scan_listed(root: &Path, paths: &[String]) -> Result<RepoFacts> {
    let started = Instant::now();
    let mut scan = Scan::read(root, paths)?;
    let read = started.elapsed();
    for path in paths {
        scan.file(path)?;
    }
    scan.settle_c_family();
    let parsed = started.elapsed();
    let linked = scan.resolve();
    scan.facts.workflows = read_workflows(root, paths);
    let done = started.elapsed();
    // One line a sync, so that a slow scan says which stage was slow.
    log::info!(
        "scanned {} files in {} ms: {} ms on the build files, {} ms parsing, {} ms linking imports, {} ms resolving names",
        paths.len(),
        done.as_millis(),
        read.as_millis(),
        (parsed - read).as_millis(),
        linked.as_millis(),
        (done - parsed - linked).as_millis()
    );
    Ok(scan.facts)
}

/// What the scan reads about the whole repository before it parses a file,
/// and what it has gathered from the files so far.
struct Scan<'a> {
    root: &'a Path,
    paths: &'a [String],
    file_set: HashSet<&'a str>,
    /// The tsconfig files and workspaces that say what a specifier names.
    js: JsRepo,
    /// The folders Python's absolute imports start at.
    py: PythonRoots,
    /// The Go modules of the repository and the packages they require.
    go: GoBuild,
    /// The name each Go folder's package gives itself.
    go_names: HashMap<String, String>,
    /// The language of every C and C++ file, which header and source are one
    /// module, and what an `#include` names: all need the other files.
    c_plan: Option<CPlan>,
    facts: RepoFacts,
    parsed: Vec<(String, ParsedFile)>,
    /// Each qualified name met so far, with where its symbol stands in
    /// `facts.symbols`.
    seen: HashMap<String, usize>,
    go_module_at: HashMap<String, usize>,
}

impl<'a> Scan<'a> {
    /// Read what the whole repository says before any source is parsed.
    fn read(root: &'a Path, paths: &'a [String]) -> Result<Self> {
        let crates = read_crates(root, paths)?;
        let facts = RepoFacts {
            crates,
            ..RepoFacts::default()
        };
        let js = JsRepo::read(paths, &|path| std::fs::read_to_string(root.join(path)).ok());
        let py = PythonRoots::read(paths, &|path| std::fs::read_to_string(root.join(path)).ok());
        let c_plan = CPlan::build(paths, &|path| std::fs::read_to_string(root.join(path)).ok());
        Ok(Self {
            root,
            paths,
            file_set: paths.iter().map(String::as_str).collect(),
            js,
            py,
            go: read_go_modules(root, paths),
            go_names: read_go_names(root, paths),
            c_plan,
            facts,
            parsed: Vec::new(),
            seen: HashMap::new(),
            go_module_at: HashMap::new(),
        })
    }

    /// What a Go import is called, from the package clause of its folder.
    fn go_import_name(&self, import: &str) -> Option<String> {
        self.go_names
            .get(&self.go.modules.folder_of(import)?)
            .cloned()
    }

    /// Record one file and, when it is source, parse it and take its symbols.
    fn file(&mut self, path: &str) -> Result<()> {
        let full = self.root.join(path);
        let meta = match std::fs::metadata(&full) {
            // A folder that took the file's name: the file is gone.
            Ok(meta) if meta.is_dir() => {
                left_the_scan(path);
                return Ok(());
            }
            Ok(meta) => meta,
            Err(e) if is_gone(&full, &e) => {
                left_the_scan(path);
                return Ok(());
            }
            Err(e) => return Err(Error::io(&full, e)),
        };
        let language = self
            .c_plan
            .as_ref()
            .and_then(|plan| plan.language.get(path).copied())
            .unwrap_or_else(|| Language::from_path(path));
        if meta.len() > MAX_SOURCE_BYTES {
            self.facts.files.push(FileRecord {
                path: path.to_string(),
                language,
                hash: String::new(),
                bytes: meta.len(),
                lines: 0,
            });
            return Ok(());
        }
        let bytes = match std::fs::read(&full) {
            Ok(bytes) => bytes,
            Err(e) if is_gone(&full, &e) => {
                left_the_scan(path);
                return Ok(());
            }
            Err(e) => return Err(Error::io(&full, e)),
        };
        let text = String::from_utf8(bytes.clone()).ok();
        self.facts.files.push(FileRecord {
            path: path.to_string(),
            language,
            hash: source_hash(&bytes),
            bytes: meta.len(),
            lines: text
                .as_deref()
                .map(|t| t.lines().count() as u32)
                .unwrap_or(0),
        });
        let Some(source) = text else {
            return Ok(());
        };
        if language == Language::Rust {
            return self.rust_file(path, &source);
        }
        // These extractors emit the module symbol themselves.
        let Some(file_parsed) = self.parse_other(path, language, &source)? else {
            return Ok(());
        };
        if file_parsed.has_errors {
            self.facts.files_with_errors.push(path.to_string());
        }
        // The symbols of C and C++ files are put together afterwards:
        // a declaration and its definition stand in different files.
        if !language.is_c_family() {
            self.take_symbols(language, &file_parsed);
        }
        self.parsed.push((path.to_string(), file_parsed));
        Ok(())
    }

    /// Parse a file that is not Rust. `None` for a language that has no
    /// extractor, and for a file in a vendored tree.
    fn parse_other(
        &self,
        path: &str,
        language: Language,
        source: &str,
    ) -> Result<Option<ParsedFile>> {
        let file_parsed = match language {
            Language::Python => {
                let (module, is_package) = self.py.module(&self.file_set, path);
                parse_python(path, &module, is_package, source)?
            }
            // JavaScript is parsed with the TSX grammar, which accepts it.
            Language::TypeScript | Language::JavaScript => {
                let resolve = |spec: &str| {
                    resolve_ts_import(&self.file_set, path, spec)
                        .or_else(|| self.js.resolve_import(&self.file_set, path, spec).0)
                        .map(|file| ts_module(&file))
                };
                let is_alias = |spec: &str| self.js.resolve_import(&self.file_set, path, spec).1;
                parse_typescript_with(path, &ts_module(path), source, &resolve, &is_alias)?
            }
            Language::Java => parse_java(path, source)?,
            Language::Kotlin => parse_kotlin(path, source)?,
            Language::CSharp => parse_csharp(path, source)?,
            Language::Go => parse_go(
                path,
                source,
                &self.go.modules.package_of(path),
                &|import: &str| self.go_import_name(import),
            )?,
            Language::C | Language::Cpp => {
                // A vendored tree has no module: it is not parsed.
                let Some((plan, module)) = self
                    .c_plan
                    .as_ref()
                    .and_then(|plan| Some((plan, plan.module.get(path)?)))
                else {
                    return Ok(None);
                };
                let dirs = plan.include_dirs(path);
                let include = |spec: &str, quoted: bool| plan.include(path, &dirs, spec, quoted);
                let input = CInput {
                    module,
                    cpp: language == Language::Cpp,
                    include: &include,
                };
                parse_c(path, source, &input)?
            }
            _ => return Ok(None),
        };
        Ok(Some(file_parsed))
    }

    /// Add the symbols of a parsed file that is neither Rust nor C family.
    fn take_symbols(&mut self, language: Language, file_parsed: &ParsedFile) {
        for symbol in &file_parsed.symbols {
            // Overloads, stubs, the files of one Java package and the
            // parts of a C# partial type share a name; keep the first.
            if first_seen(&mut self.seen, &symbol.qualified, self.facts.symbols.len()) {
                if language == Language::Go && symbol.kind == SymbolKind::Module {
                    self.go_module_at
                        .insert(symbol.qualified.clone(), self.facts.symbols.len());
                }
                self.facts.symbols.push(symbol.clone());
            } else if language == Language::CSharp {
                merge_partial(
                    &mut self.facts.symbols[self.seen[&symbol.qualified]],
                    symbol,
                );
            } else if language == Language::Go
                && symbol.kind == SymbolKind::Module
                && let Some(at) = self.go_module_at.get(&symbol.qualified)
            {
                merge_package(&mut self.facts.symbols, *at, symbol);
            }
        }
    }

    /// Parse a Rust file and take its module symbol and its symbols.
    fn rust_file(&mut self, path: &str, source: &str) -> Result<()> {
        let module = module_path(&self.facts.crates, path);
        let file_parsed = parse_rust(path, &module, source)?;
        if file_parsed.has_errors {
            self.facts.files_with_errors.push(path.to_string());
        }
        if first_seen(&mut self.seen, &module, self.facts.symbols.len()) {
            let name = module.rsplit("::").next().unwrap_or(&module).to_string();
            let parent = module.rsplit_once("::").map(|(p, _)| p.to_string());
            self.facts.symbols.push(Symbol {
                qualified: module.clone(),
                name,
                kind: SymbolKind::Module,
                visibility: Visibility::Public,
                file: path.to_string(),
                start_line: 1,
                end_line: source.lines().count().max(1) as u32,
                signature: format!("mod {}", module.rsplit("::").next().unwrap_or(&module)),
                doc: inner_doc(source),
                parent,
                attrs: Vec::new(),
            });
        }
        for symbol in &file_parsed.symbols {
            // `#[cfg]` twins and inline/file module pairs share a name; keep the first.
            if first_seen(&mut self.seen, &symbol.qualified, self.facts.symbols.len()) {
                self.facts.symbols.push(symbol.clone());
            }
        }
        self.parsed.push((path.to_string(), file_parsed));
        Ok(())
    }

    /// Put the symbols of the C and C++ files together.
    fn settle_c_family(&mut self) {
        if let Some(plan) = &self.c_plan {
            for symbol in merge_c_family(&mut self.parsed, plan) {
                if first_seen(&mut self.seen, &symbol.qualified, self.facts.symbols.len()) {
                    self.facts.symbols.push(symbol);
                }
            }
        }
    }

    /// Link the imports, resolve every reference to an edge and sort the
    /// symbols. Returns how long the linking took.
    fn resolve(&mut self) -> Duration {
        let started = Instant::now();
        // The packages the repository's projects reference tell which package a
        // C# namespace outside the repository belongs to.
        let mut nuget: Vec<String> = Vec::new();
        for path in self
            .paths
            .iter()
            .filter(|p| p.ends_with(".csproj") || p.ends_with(".props"))
        {
            if let Ok(text) = std::fs::read_to_string(self.root.join(path)) {
                nuget.extend(nuget_ids(&text));
            }
        }
        nuget.sort();
        nuget.dedup();
        link_imports(&mut self.parsed, &nuget, &self.go);
        let linked = started.elapsed();
        let facts = &self.facts;
        let parsed = &self.parsed;
        // The first segment of every Python, TypeScript, Java, Kotlin, C# and Go module is a
        // root that paths may start at, as crate names are for Rust.
        let mut roots: Vec<&str> = facts.crates.iter().map(|c| c.name.as_str()).collect();
        roots.extend(
            facts
                .symbols
                .iter()
                .filter(|s| {
                    s.kind == SymbolKind::Module && Language::from_path(&s.file) != Language::Rust
                })
                .filter_map(|s| s.qualified.split("::").next()),
        );
        #[cfg(test)]
        let reference = COMPARE_WITH_FULL_GLOBS.with(std::cell::Cell::get).then(|| {
            let resolver =
                Resolver::new(&facts.symbols, parsed, roots.clone()).with_crates(&facts.crates);
            resolver.visit_all_globs(true);
            resolver.resolve(parsed)
        });
        let resolved = Resolver::new(&facts.symbols, parsed, roots)
            .with_crates(&facts.crates)
            .resolve(parsed);
        #[cfg(test)]
        if let Some(reference) = &reference {
            assert_same_edges(reference, &resolved);
        }
        self.facts.edges = resolved.edges;
        self.facts.external_uses = resolved.external_uses;
        self.facts
            .symbols
            .sort_by(|a, b| a.qualified.cmp(&b.qualified));
        linked
    }
}

/// The crates of the repository, from its `Cargo.toml` files.
fn read_crates(root: &Path, paths: &[String]) -> Result<Vec<CrateInfo>> {
    let mut crates = Vec::new();
    for path in paths.iter().filter(|p| p.ends_with("Cargo.toml")) {
        let dir = path
            .strip_suffix("Cargo.toml")
            .unwrap()
            .trim_end_matches('/');
        let full = root.join(path);
        let text = match std::fs::read_to_string(&full) {
            Ok(text) => text,
            Err(e) if is_gone(&full, &e) => {
                left_the_scan(path);
                continue;
            }
            Err(e) => return Err(Error::io(&full, e)),
        };
        // A broken manifest must not abort indexing of the rest of the repo.
        if let Ok(Some(info)) = parse_manifest(dir, &text, paths) {
            crates.push(info);
        }
    }
    Ok(crates)
}

/// The Go modules of the repository name the packages inside them, and
/// what they require tells which imports leave the repository.
fn read_go_modules(root: &Path, paths: &[String]) -> GoBuild {
    let mut go = GoBuild::default();
    for path in paths
        .iter()
        .filter(|p| p.rsplit('/').next() == Some("go.mod"))
    {
        let Ok(text) = std::fs::read_to_string(root.join(path)) else {
            continue;
        };
        let parsed_mod = parse_go_mod(&text);
        if !parsed_mod.module.is_empty() {
            let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
            go.modules.list.push((dir.to_string(), parsed_mod.module));
        }
        go.requires
            .extend(parsed_mod.requires.into_iter().map(|r| r.path));
        go.requires
            .extend(parsed_mod.replaces.into_iter().map(|r| r.old));
    }
    go.requires.sort();
    go.requires.dedup();
    go
}

/// The names the Go packages give themselves tell what an import is called.
fn read_go_names(root: &Path, paths: &[String]) -> HashMap<String, String> {
    let mut go_names: HashMap<String, String> = HashMap::new();
    for path in paths
        .iter()
        .filter(|p| p.ends_with(".go") && !p.ends_with("_test.go"))
    {
        let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
        if go_names.contains_key(dir) {
            continue;
        }
        // The package clause stands above the first declaration: the top of
        // the file is enough.
        let head = std::fs::File::open(root.join(path)).ok().and_then(|file| {
            let mut head = Vec::new();
            file.take(16 * 1024).read_to_end(&mut head).ok()?;
            Some(String::from_utf8_lossy(&head).into_owned())
        });
        if let Some(name) = head.as_deref().and_then(package_name) {
            go_names.insert(dir.to_string(), name.to_string());
        }
    }
    go_names
}

/// Tests: the edges of the indexed search are those of the full search.
#[cfg(test)]
fn assert_same_edges(reference: &Resolved, resolved: &Resolved) {
    let only_in = |a: &[Edge], b: &[Edge]| -> Vec<String> {
        let b: HashSet<&Edge> = b.iter().collect();
        a.iter()
            .filter(|e| !b.contains(e))
            .take(5)
            .map(|e| format!("{} -> {} ({:?})", e.src, e.dst, e.kind))
            .collect()
    };
    assert_eq!(
        only_in(&reference.edges, &resolved.edges),
        Vec::<String>::new(),
        "edges only the full search has"
    );
    assert_eq!(
        only_in(&resolved.edges, &reference.edges),
        Vec::<String>::new(),
        "edges only the indexed search has"
    );
    assert!(reference.edges == resolved.edges);
    assert!(reference.external_uses == resolved.external_uses);
}

#[cfg(test)]
mod tests;
