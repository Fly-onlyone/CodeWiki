//! Name resolution without a compiler.
//!
//! Turns the per-file facts into graph edges. Resolution is heuristic, so each
//! edge records how it was matched; see [`cl_core::Confidence`].

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use cl_core::{Confidence, Edge, EdgeKind, Language, Symbol, SymbolKind, Visibility, file_node};

use crate::kotlin::EXTENSION_ATTR;
use crate::rust::ParsedFile;
use crate::workspace::CrateInfo;

mod c;
mod comp;
mod edges;
mod globs;
mod lookup;

use comp::{Closure, Comp, Follows, GlobIndex};

/// A `use` of a crate that is not part of the repository.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExternalUse {
    pub file: String,
    pub krate: String,
    /// What the file imports from the crate, as its language writes it
    /// (`extract::Path`, `adapters.HTTPAdapter`, `*`), in name order. Empty
    /// when the file names only the crate itself. A module is left out
    /// when a name inside it is listed.
    pub names: Vec<String>,
}

/// `names` without each one that only leads to another: `de` beside
/// `de::Visitor`.
fn leaves(names: BTreeSet<String>) -> Vec<String> {
    names
        .iter()
        .filter(|name| {
            !names.iter().any(|other| {
                other
                    .strip_prefix(name.as_str())
                    .is_some_and(|rest| rest.starts_with("::") || rest.starts_with('.'))
            })
        })
        .cloned()
        .collect()
}

#[derive(Debug, Default)]
pub struct Resolved {
    pub edges: Vec<Edge>,
    pub external_uses: Vec<ExternalUse>,
}

/// Crates that ship with the toolchain; never reported as integrations.
const TOOLCHAIN_CRATES: [&str; 5] = ["std", "core", "alloc", "proc_macro", "test"];

const MAX_REEXPORT_DEPTH: usize = 6;

/// The module a Rust symbol is declared in: its qualified name without its
/// own name, and without the type for a method (`module::Type::name`).
fn home_module(symbol: &Symbol) -> &str {
    let levels = if symbol.kind == SymbolKind::Method {
        2
    } else {
        1
    };
    let mut end = symbol.qualified.len();
    for _ in 0..levels {
        end = symbol.qualified[..end].rfind("::").unwrap_or(0);
    }
    &symbol.qualified[..end]
}

/// `module` is `outer` or nested inside it.
fn within(module: &str, outer: &str) -> bool {
    module
        .strip_prefix(outer)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
}

/// A file of an integration test, a bench or an example: a crate of its
/// own, whose items the library cannot name.
fn is_separate_target(file: &str) -> bool {
    let dirs: Vec<&str> = file.split('/').collect();
    let dirs = &dirs[..dirs.len().saturating_sub(1)];
    !dirs.contains(&"src")
        && dirs
            .iter()
            .any(|d| matches!(*d, "tests" | "benches" | "examples"))
}

/// Whether Rust code in `module` can name `symbol`: a private item in its
/// own module and the ones inside it, a `pub(crate)` item in its crate, and
/// an item of a test, bench or example only from that file.
fn visible_from(symbol: &Symbol, module: &str) -> bool {
    let home = home_module(symbol);
    if is_separate_target(&symbol.file) {
        return within(module, home);
    }
    match symbol.visibility {
        Visibility::Public => true,
        Visibility::Crate => module.split("::").next() == home.split("::").next(),
        Visibility::Private => within(module, home),
    }
}

/// Method names so common in the standard library that a receiver of unknown
/// type almost never means a repository method of the same name.
const COMMON_METHODS: [&str; 64] = [
    "all",
    "any",
    "as_ref",
    "as_str",
    "build",
    "chain",
    "chars",
    "clear",
    "clone",
    "cloned",
    "cmp",
    "collect",
    "contains",
    "copied",
    "count",
    "default",
    "drain",
    "entry",
    "eq",
    "extend",
    "filter",
    "find",
    "first",
    "flatten",
    "fmt",
    "from",
    "get",
    "hash",
    "insert",
    "into",
    "is_empty",
    "iter",
    "join",
    "keys",
    "last",
    "len",
    "lines",
    "lock",
    "map",
    "max",
    "min",
    "new",
    "next",
    "parse",
    "pop",
    "position",
    "push",
    "read",
    "recv",
    "remove",
    "rev",
    "send",
    "skip",
    "sort",
    "split",
    "sum",
    "take",
    "to_owned",
    "to_string",
    "trim",
    "unwrap",
    "values",
    "write",
    "zip",
];

/// The same for C#, whose method names are capitalized. The lookup is by
/// exact name, so `Add` and `add` stay apart.
const COMMON_CSHARP_METHODS: [&str; 52] = [
    "Add",
    "AddRange",
    "All",
    "Any",
    "Append",
    "AsEnumerable",
    "Clear",
    "Clone",
    "Close",
    "CompareTo",
    "Contains",
    "ContainsKey",
    "Copy",
    "Count",
    "Dispose",
    "DisposeAsync",
    "Equals",
    "Exists",
    "First",
    "FirstOrDefault",
    "ForEach",
    "Get",
    "GetHashCode",
    "GetType",
    "Insert",
    "Invoke",
    "Join",
    "Last",
    "Load",
    "Max",
    "Min",
    "Parse",
    "Read",
    "ReadAsync",
    "Remove",
    "Reverse",
    "Select",
    "Send",
    "Set",
    "Single",
    "Skip",
    "Sort",
    "Split",
    "Start",
    "Stop",
    "Sum",
    "Take",
    "ToArray",
    "ToList",
    "ToString",
    "TryGetValue",
    "Where",
];

/// The same for Go, whose exported names are capitalized: methods of the
/// standard library that nearly every receiver of unknown type has.
const COMMON_GO_METHODS: [&str; 52] = [
    "Add",
    "Append",
    "Clear",
    "Clone",
    "Close",
    "Contains",
    "Copy",
    "Delete",
    "Do",
    "Done",
    "Err",
    "Error",
    "Exec",
    "Flush",
    "Format",
    "Get",
    "Handle",
    "Info",
    "Init",
    "Join",
    "Len",
    "Less",
    "Load",
    "Lock",
    "Log",
    "Marshal",
    "Next",
    "Open",
    "Parse",
    "Print",
    "Printf",
    "Put",
    "Query",
    "Read",
    "Remove",
    "Reset",
    "Run",
    "Scan",
    "Send",
    "Set",
    "Start",
    "Stop",
    "Store",
    "String",
    "Swap",
    "Unlock",
    "Unmarshal",
    "Update",
    "Wait",
    "Write",
    "WriteString",
    "Value",
];

/// The same for Kotlin: the scope functions, the collection and string
/// extensions and the infix functions of its standard library, which any
/// receiver of unknown type may be given. They are extension functions of
/// the platform, so a repository function of the same name is no answer.
const COMMON_KOTLIN_METHODS: [&str; 81] = [
    "also",
    "any",
    "apply",
    "associate",
    "associateBy",
    "contains",
    "count",
    "downTo",
    "drop",
    "emptyList",
    "filter",
    "filterIsInstance",
    "filterNot",
    "filterNotNull",
    "first",
    "firstOrNull",
    "flatMap",
    "forEach",
    "forEachIndexed",
    "getOrDefault",
    "getOrNull",
    "getOrPut",
    "groupBy",
    "isEmpty",
    "isNotEmpty",
    "isNullOrBlank",
    "isNullOrEmpty",
    "joinToString",
    "last",
    "lastOrNull",
    "let",
    "listOf",
    "map",
    "mapNotNull",
    "mapOf",
    "mapValues",
    "max",
    "maxOrNull",
    "min",
    "minOrNull",
    "none",
    "onEach",
    "orEmpty",
    "plus",
    "reversed",
    "run",
    "sorted",
    "sortedBy",
    "sortedByDescending",
    "sortedWith",
    "split",
    "step",
    "substring",
    "sumOf",
    "take",
    "takeIf",
    "takeUnless",
    "to",
    "toInt",
    "toList",
    "toLong",
    "toMap",
    "toMutableList",
    "toMutableMap",
    "toSet",
    "toString",
    "trim",
    "trimIndent",
    "until",
    "use",
    "with",
    "withIndex",
    "zip",
    "launch",
    "async",
    "emit",
    "collect",
    "lazy",
    "require",
    "check",
    "error",
];

/// The same for C and C++: the calls of the standard library, the C library
/// and the usual containers that a receiver of unknown type nearly always
/// means.
const COMMON_C_METHODS: &[&str] = &[
    "abort",
    "append",
    "assign",
    "assert",
    "at",
    "atoi",
    "back",
    "begin",
    "c_str",
    "cbegin",
    "cend",
    "clear",
    "close",
    "count",
    "data",
    "detach",
    "emplace",
    "emplace_back",
    "empty",
    "end",
    "eof",
    "erase",
    "exit",
    "fail",
    "fclose",
    "fflush",
    "fgets",
    "find",
    "first",
    "flush",
    "fopen",
    "fprintf",
    "fputs",
    "fread",
    "free",
    "front",
    "fwrite",
    "get",
    "good",
    "has_value",
    "init",
    "insert",
    "join",
    "length",
    "load",
    "lock",
    "malloc",
    "memcmp",
    "memcpy",
    "memmove",
    "memset",
    "notify_all",
    "notify_one",
    "open",
    "pop",
    "pop_back",
    "pop_front",
    "print",
    "printf",
    "push",
    "push_back",
    "push_front",
    "puts",
    "rbegin",
    "read",
    "realloc",
    "release",
    "rend",
    "reserve",
    "reset",
    "resize",
    "run",
    "second",
    "set",
    "size",
    "snprintf",
    "sprintf",
    "start",
    "stop",
    "store",
    "str",
    "strcat",
    "strcmp",
    "strcpy",
    "strlen",
    "strncmp",
    "strncpy",
    "substr",
    "swap",
    "top",
    "unlock",
    "update",
    "value",
    "value_or",
    "wait",
    "what",
    "write",
];

/// What a name stands for at the place it is written, in C and C++ code.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    /// An `#include`: a module.
    Module,
    Type,
    Call,
    Value,
}

fn same_language(a: Language, b: Language) -> bool {
    a == b || (a.is_c_family() && b.is_c_family())
}

pub struct Resolver<'a> {
    symbols: HashMap<&'a str, &'a Symbol>,
    by_name: HashMap<&'a str, Vec<&'a Symbol>>,
    /// module -> alias -> absolute path
    imports: HashMap<String, HashMap<String, Vec<String>>>,
    /// module -> absolute paths of glob-imported modules
    globs: HashMap<String, Vec<Vec<String>>>,
    crate_names: HashSet<&'a str>,
    /// Namespaces of C# code. Their `using` lines are no re-exports, so a
    /// name is never followed through them while a path is resolved.
    csharp_modules: HashSet<String>,
    /// Packages of Go code. An import there binds a name in one file and
    /// re-exports nothing, so a name is never followed through one.
    go_modules: HashSet<String>,
    /// Packages that hold Kotlin code. As in Go, an import there binds a
    /// name in one file and re-exports nothing; Kotlin files also import
    /// with `*` often, which would make the search through re-exports grow
    /// with every glob of every package on the way.
    kotlin_modules: HashSet<String>,
    /// crate -> the crates its manifest lets its code name, itself excluded
    crate_deps: HashMap<&'a str, HashSet<&'a str>>,
    /// The modules of C and C++ code: a header with its source. A name there
    /// is found in the module, in what it includes, and in what those
    /// include, and nowhere else (see `lookup_c`).
    c_modules: HashSet<String>,
    /// What the modules of C and C++ code include, by number.
    c_includes: c::Includes,
    /// Every namespace some symbol was declared in, by segment.
    c_namespaces: HashSet<String>,
    /// The walks through includes from the modules asked about lately (see
    /// `c_depth`).
    c_seen: RefCell<c::Walks>,
    /// Path prefix -> the segments that follow it in some symbol, in some
    /// module that has imports or globs, or as an import alias. Worked out
    /// when first asked.
    follows: OnceCell<Follows>,
    /// module -> which of its glob targets can provide which name. Worked out
    /// when first asked.
    glob_index: RefCell<HashMap<String, Rc<GlobIndex>>>,
    /// Glob target -> the component of globs it is in, worked out when first
    /// asked.
    provided: RefCell<HashMap<Vec<String>, Rc<Comp>>>,
    /// How many more names the unions of components and the indexes of
    /// barrels may hold (see [`INDEX_NAMES`]).
    index_room: Cell<usize>,
    /// [`Self::by_bare_name`] results that do not depend on the caller's
    /// module beyond its crate.
    bare_names: RefCell<HashMap<BareKey, Option<(&'a Symbol, Confidence)>>>,
    /// Name -> its Rust symbols, grouped for [`Self::by_bare_name`].
    rust_bare: RefCell<HashMap<String, Rc<lookup::BareIndex<'a>>>>,
    /// Name -> its C and C++ symbols, grouped for [`Self::by_bare_name`].
    c_bare: RefCell<HashMap<String, Rc<c::CBareIndex<'a>>>>,
    /// Tests: visit every glob target.
    #[cfg(test)]
    all_globs: Cell<bool>,
    /// Tests: the names stored in the indexes of glob targets.
    #[cfg(test)]
    index_entries: Cell<usize>,
    /// Tests: the glob targets visited.
    #[cfg(test)]
    glob_steps: Cell<usize>,
    /// Tests: the symbols `by_bare_name` looked at.
    #[cfg(test)]
    bare_scanned: Cell<usize>,
    /// Tests: the modules the walks through C includes met.
    #[cfg(test)]
    c_steps: Cell<usize>,
    /// Tests: the headers of a bare name found among the modules a walk met.
    #[cfg(test)]
    c_bare_by_walk: Cell<usize>,
}

/// What [`Resolver::by_bare_name`] answers for: the name, the language of the
/// caller, the crate of its module, and `private_here`.
type BareKey = (String, Language, String, bool);

/// A module with at most this many glob targets tests each of them: a test
/// is one probe of a set the targets share, and stores nothing for the module.
const FEW_GLOBS: usize = 64;

/// The names that the unions of components and the indexes of barrels may
/// hold together. Past it a component may provide any name and a barrel
/// tests each of its targets, which costs time and no memory.
const INDEX_NAMES: usize = 1_000_000;

#[cfg(test)]
thread_local! {
    /// Tests: the room to give a new resolver in place of [`INDEX_NAMES`].
    static INDEX_ROOM: Cell<Option<usize>> = const { Cell::new(None) };
}

fn index_names() -> usize {
    #[cfg(test)]
    if let Some(room) = INDEX_ROOM.with(|r| r.get()) {
        return room;
    }
    INDEX_NAMES
}

/// Whether a path's text may split into segments other than its own.
fn is_ambiguous(path: &str) -> bool {
    path.contains(":::") || path.starts_with(':') || path.ends_with(':')
}

impl<'a> Resolver<'a> {
    pub fn new(
        symbols: &'a [Symbol],
        files: &[(String, ParsedFile)],
        crate_names: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        let mut map = HashMap::new();
        let mut by_name: HashMap<&str, Vec<&Symbol>> = HashMap::new();
        for s in symbols {
            map.entry(s.qualified.as_str()).or_insert(s);
            by_name.entry(s.name.as_str()).or_default().push(s);
        }
        let mut this = Self {
            symbols: map,
            by_name,
            imports: HashMap::new(),
            globs: HashMap::new(),
            crate_names: crate_names.into_iter().collect(),
            csharp_modules: HashSet::new(),
            go_modules: symbols
                .iter()
                .filter(|s| {
                    s.kind == SymbolKind::Module && Language::from_path(&s.file) == Language::Go
                })
                .map(|s| s.qualified.clone())
                .collect(),
            // The module symbol stands for a package in the file that came
            // first, which may be a Java file, so look at every file.
            kotlin_modules: files
                .iter()
                .filter(|(path, _)| Language::from_path(path) == Language::Kotlin)
                .flat_map(|(_, parsed)| &parsed.symbols)
                .filter(|s| s.kind == SymbolKind::Module)
                .map(|s| s.qualified.clone())
                .collect(),
            crate_deps: HashMap::new(),
            c_modules: HashSet::new(),
            c_includes: c::Includes::default(),
            c_namespaces: HashSet::new(),
            c_seen: RefCell::new(c::Walks::default()),
            follows: OnceCell::new(),
            glob_index: RefCell::new(HashMap::new()),
            provided: RefCell::new(HashMap::new()),
            index_room: Cell::new(index_names()),
            bare_names: RefCell::new(HashMap::new()),
            rust_bare: RefCell::new(HashMap::new()),
            c_bare: RefCell::new(HashMap::new()),
            #[cfg(test)]
            all_globs: Cell::new(false),
            #[cfg(test)]
            glob_steps: Cell::new(0),
            #[cfg(test)]
            index_entries: Cell::new(0),
            #[cfg(test)]
            bare_scanned: Cell::new(0),
            #[cfg(test)]
            c_steps: Cell::new(0),
            #[cfg(test)]
            c_bare_by_walk: Cell::new(0),
        };
        this.see_c_modules(symbols, files);
        this.see_enclosing_namespaces();
        for (file, parsed) in files {
            let rust = Language::from_path(file) == Language::Rust;
            for u in &parsed.uses {
                // `use fmt::Write as _` gives the trait no name: `_` is the
                // type to infer. In other languages it is a name.
                if rust && u.alias == "_" {
                    continue;
                }
                let Some(mut abs) = this.absolutize(&u.path, &u.scope, None) else {
                    continue;
                };
                // `use text::shout` inside `my_util` names a local module, not
                // an external crate, when `my_util::text` exists.
                let local = format!("{}::{}", u.scope, abs[0]);
                if !this.crate_names.contains(abs[0].as_str())
                    && this.symbols.contains_key(local.as_str())
                {
                    let mut full: Vec<String> = u.scope.split("::").map(str::to_string).collect();
                    full.append(&mut abs);
                    abs = full;
                }
                if u.glob {
                    this.globs.entry(u.scope.clone()).or_default().push(abs);
                } else {
                    this.imports
                        .entry(u.scope.clone())
                        .or_default()
                        .insert(u.alias.clone(), abs);
                }
            }
        }
        // A target globbed twice answers nothing the first copy did not: the
        // search for a name is the same at both.
        for list in this.globs.values_mut() {
            let mut seen: HashSet<Vec<String>> = HashSet::new();
            list.retain(|target| seen.insert(target.clone()));
        }
        this
    }

    /// Tests: visit every glob target, or only the ones that can provide a
    /// name.
    #[cfg(test)]
    pub(crate) fn visit_all_globs(&self, all: bool) {
        self.all_globs.set(all);
    }

    /// C# code sees the types of the namespaces around its own without a
    /// `using`: in `A.B.C`, the types of `A.B` and `A`. Each namespace of a
    /// C# file opens its ancestors as glob imports, nearest first. These are
    /// no import of any file, so they give no import edge.
    fn see_enclosing_namespaces(&mut self) {
        let mut modules: Vec<&str> = self
            .symbols
            .values()
            .filter(|s| {
                s.kind == SymbolKind::Module && Language::from_path(&s.file) == Language::CSharp
            })
            .map(|s| s.qualified.as_str())
            .collect();
        modules.sort_unstable();
        self.csharp_modules = modules.iter().map(|m| m.to_string()).collect();
        for module in modules {
            let segments: Vec<&str> = module.split("::").collect();
            let ancestors: Vec<Vec<String>> = (1..segments.len())
                .rev()
                .map(|k| segments[..k].iter().map(|s| s.to_string()).collect())
                .collect();
            if !ancestors.is_empty() {
                self.globs
                    .entry(module.to_string())
                    .or_default()
                    .extend(ancestors);
            }
        }
    }

    /// Rewrite `crate`, `self`, `super` and `Self` prefixes to absolute form.
    /// Paths with no such prefix are returned unchanged (still relative).
    fn absolutize(
        &self,
        path: &[String],
        module: &str,
        self_type: Option<&str>,
    ) -> Option<Vec<String>> {
        let first = path.first()?;
        let split = |s: &str| s.split("::").map(str::to_string).collect::<Vec<_>>();
        let mut base: Vec<String> = match first.as_str() {
            "crate" => vec![module.split("::").next()?.to_string()],
            "self" => split(module),
            "super" => {
                let mut m = split(module);
                m.pop();
                m
            }
            "Self" => split(self_type?),
            _ => return Some(path.to_vec()),
        };
        let mut rest = &path[1..];
        while rest.first().is_some_and(|s| s == "super") {
            base.pop();
            rest = &rest[1..];
        }
        base.extend(rest.iter().cloned());
        Some(base)
    }

    /// Resolve an absolute path, following re-exports through `use` aliases
    /// and glob imports of the modules along the way.
    ///
    /// A segment that names an item of its module is that item: the globs of
    /// the module are not searched for it, as Rust's own items shadow its
    /// glob imports. Without that, modules that glob each other (a crate
    /// root's `use app::*`, `app`'s `pub(crate) use render::*`, each child's
    /// `use crate::*`) give every module path endless aliases
    /// (`app::render::app::menus::…`), and each name that resolves to
    /// nothing tried all of them to the depth limit: some ten thousand
    /// steps for each name, which never ended on a real crate.
    fn resolve_abs(&self, segs: &[String], depth: usize) -> Option<&'a Symbol> {
        if let Some(s) = self.symbols.get(segs.join("::").as_str()) {
            return Some(s);
        }
        if depth >= MAX_REEXPORT_DEPTH {
            return None;
        }
        for i in (1..segs.len()).rev() {
            let module = segs[..i].join("::");
            if self.csharp_modules.contains(&module)
                || self.go_modules.contains(&module)
                || self.kotlin_modules.contains(&module)
            {
                continue;
            }
            if let Some(target) = self.imports.get(&module).and_then(|m| m.get(&segs[i])) {
                let mut next = target.clone();
                next.extend(segs[i + 1..].iter().cloned());
                if next != segs
                    && let Some(s) = self.resolve_abs(&next, depth + 1)
                {
                    return Some(s);
                }
            }
            // The whole path is no symbol, so only a segment before the
            // last can be an item of its module.
            let item = i + 1 < segs.len()
                && self
                    .symbols
                    .contains_key(format!("{module}::{}", segs[i]).as_str());
            if let Some(globs) = self.globs.get(&module).filter(|_| !item) {
                for p in self.glob_positions(&module, &segs[i], globs) {
                    #[cfg(test)]
                    self.glob_steps.set(self.glob_steps.get() + 1);
                    let mut next = globs[p].clone();
                    next.extend(segs[i..].iter().cloned());
                    if next != segs
                        && let Some(s) = self.resolve_abs(&next, depth + 1)
                    {
                        return Some(s);
                    }
                }
            }
        }
        None
    }

    /// Whether a module is one whose imports and globs a path is never
    /// followed through.
    fn is_opaque(&self, module: &str) -> bool {
        self.csharp_modules.contains(module)
            || self.go_modules.contains(module)
            || self.kotlin_modules.contains(module)
    }

    /// Tell the resolver which crates each Cargo package depends on, so that a
    /// name never matches a method in a crate the caller cannot reach.
    pub fn with_crates(mut self, crates: &'a [CrateInfo]) -> Self {
        self.crate_deps = crates
            .iter()
            .map(|c| {
                let deps = c.code_deps.iter().map(String::as_str).collect();
                (c.name.as_str(), deps)
            })
            .collect();
        self
    }
}

#[cfg(test)]
mod tests;
