//! Name resolution without a compiler.
//!
//! Turns the per-file facts into graph edges. Resolution is heuristic, so each
//! edge records how it was matched; see [`cw_core::Confidence`].

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use cw_core::{Confidence, Edge, EdgeKind, Language, Symbol, SymbolKind, Visibility, file_node};

use crate::kotlin::EXTENSION_ATTR;
use crate::rust::ParsedFile;
use crate::workspace::CrateInfo;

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
    /// module -> the modules its files include directly.
    c_includes: HashMap<String, Vec<String>>,
    /// Every namespace some symbol was declared in, by segment.
    c_namespaces: HashSet<String>,
    /// module -> the modules it sees and how far (0 itself, 1 included
    /// directly, 2 and more through other headers). Worked out when first
    /// asked.
    c_seen: RefCell<HashMap<String, Rc<HashMap<String, u8>>>>,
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

/// The segments that follow each prefix of the paths the resolver knows, and
/// the paths whose text cannot be told from other paths (a colon at an end
/// of a segment).
struct Follows {
    next: HashMap<String, HashSet<String>>,
    ambiguous: Vec<String>,
}

/// A name is searched for this many globs away from a target at most: a
/// search goes no deeper than [`MAX_REEXPORT_DEPTH`].
const GLOB_HOPS: usize = MAX_REEXPORT_DEPTH;

/// A strongly connected component of the graph of glob targets (a target
/// leads to the targets its module globs). What a component provides is its
/// own first segments and what the components it leads to provide, up to
/// [`GLOB_HOPS`] away. A component with one link holds that link and no copy
/// of its names, so a chain of targets costs a little for each; one with
/// several links holds the union, which is then shared by every target that
/// leads to it.
struct Comp {
    /// The first segments that follow the targets of the component.
    own: HashSet<String>,
    /// A target of the component, or one close to it, may provide any name.
    open: bool,
    /// The components it leads to.
    links: Vec<Rc<Comp>>,
    /// Everything provided within [`GLOB_HOPS`], for a component that has
    /// several links.
    all: Option<HashSet<String>>,
}

impl Drop for Comp {
    /// A long chain of components is dropped one by one, not by recursion.
    fn drop(&mut self) {
        let mut pending = std::mem::take(&mut self.links);
        while let Some(link) = pending.pop() {
            if let Ok(mut comp) = Rc::try_unwrap(link) {
                pending.append(&mut comp.links);
            }
        }
    }
}

impl Comp {
    fn names(&self) -> &HashSet<String> {
        self.all.as_ref().unwrap_or(&self.own)
    }

    /// Visit this component and those it leads to, nearest first, until
    /// `visit` says stop; whether it did.
    fn walk(&self, mut visit: impl FnMut(&Comp) -> bool) -> bool {
        let mut seen: HashSet<*const Comp> = HashSet::new();
        seen.insert(self);
        let mut level: Vec<&Comp> = vec![self];
        for _ in 0..=GLOB_HOPS {
            let mut next: Vec<&Comp> = Vec::new();
            for comp in level {
                if visit(comp) {
                    return true;
                }
                if comp.all.is_none() {
                    for link in &comp.links {
                        if seen.insert(Rc::as_ptr(link)) {
                            next.push(link);
                        }
                    }
                }
            }
            level = next;
        }
        false
    }

    /// Whether the component may provide a name that starts with `first`.
    /// A recorded component leads to one component at most unless it holds
    /// the union, so this follows a single line of links.
    fn provides(&self, first: &str) -> bool {
        let mut comp = self;
        for _ in 0..=GLOB_HOPS {
            if comp.open || comp.names().contains(first) {
                return true;
            }
            debug_assert!(comp.all.is_some() || comp.links.len() <= 1);
            match comp.links.first() {
                Some(next) if comp.all.is_none() => comp = next,
                _ => return false,
            }
        }
        false
    }

    /// Everything the component provides, when that is at most `room` names.
    fn closure(&self, room: usize) -> Closure {
        let mut names: HashSet<String> = HashSet::new();
        let mut open = false;
        let stopped = self.walk(|c| {
            open = c.open;
            if !open {
                names.extend(c.names().iter().cloned());
            }
            open || names.len() > room
        });
        match (stopped, open) {
            (false, _) => Closure::Names(names),
            (true, true) => Closure::Open,
            (true, false) => Closure::TooMany,
        }
    }
}

/// What [`Comp::closure`] found.
enum Closure {
    Names(HashSet<String>),
    /// The component may provide any name.
    Open,
    /// More names than there was room for.
    TooMany,
}

/// The glob targets of one module that can provide a name, by position in
/// its list of globs (see [`Resolver::glob_positions`]).
enum GlobIndex {
    /// The component of each target, in order.
    Few(Vec<Rc<Comp>>),
    /// A barrel. The targets with the same component are a group.
    Many {
        /// The first segment of a name -> the groups that can provide it.
        by_name: HashMap<String, Vec<usize>>,
        /// The positions of the targets of each group, ascending.
        groups: Vec<Vec<usize>>,
        /// The positions of the targets that may provide any name, ascending.
        open: Vec<usize>,
    },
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
            c_includes: HashMap::new(),
            c_namespaces: HashSet::new(),
            c_seen: RefCell::new(HashMap::new()),
            follows: OnceCell::new(),
            glob_index: RefCell::new(HashMap::new()),
            provided: RefCell::new(HashMap::new()),
            index_room: Cell::new(index_names()),
            bare_names: RefCell::new(HashMap::new()),
            #[cfg(test)]
            all_globs: Cell::new(false),
            #[cfg(test)]
            glob_steps: Cell::new(0),
            #[cfg(test)]
            index_entries: Cell::new(0),
            #[cfg(test)]
            bare_scanned: Cell::new(0),
        };
        this.see_c_modules(symbols, files);
        this.see_enclosing_namespaces();
        for (_, parsed) in files {
            for u in &parsed.uses {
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

    /// Find the modules of C and C++ code, what each includes, and the
    /// namespaces that were declared.
    fn see_c_modules(&mut self, symbols: &[Symbol], files: &[(String, ParsedFile)]) {
        for s in symbols {
            if Language::from_path(&s.file).is_c_family() {
                if s.kind == SymbolKind::Module {
                    self.c_modules.insert(s.qualified.clone());
                }
                for attr in &s.attrs {
                    if let Some(namespace) = attr.strip_prefix(crate::c::NAMESPACE_ATTR) {
                        self.c_namespaces
                            .extend(namespace.split("::").map(str::to_string));
                    }
                }
            }
        }
        if self.c_modules.is_empty() {
            return;
        }
        for (_, parsed) in files {
            for u in &parsed.uses {
                if u.glob && self.c_modules.contains(&u.scope) {
                    let included = u.path.join("::");
                    if included != u.scope && self.c_modules.contains(&included) {
                        let list = self.c_includes.entry(u.scope.clone()).or_default();
                        if !list.contains(&included) {
                            list.push(included);
                        }
                    }
                }
            }
        }
    }

    /// The modules `module` sees, nearest first: itself, what its files
    /// include, and what those include. Transitive, as the preprocessor is.
    fn c_seen(&self, module: &str) -> Rc<HashMap<String, u8>> {
        if let Some(found) = self.c_seen.borrow().get(module) {
            return Rc::clone(found);
        }
        let mut seen: HashMap<String, u8> = HashMap::new();
        seen.insert(module.to_string(), 0);
        let mut frontier = vec![module.to_string()];
        let mut depth = 0u8;
        while !frontier.is_empty() && depth < 8 {
            depth = depth.saturating_add(1);
            let mut next = Vec::new();
            for current in frontier {
                for included in self.c_includes.get(&current).into_iter().flatten() {
                    if !seen.contains_key(included) {
                        seen.insert(included.clone(), depth.min(2));
                        next.push(included.clone());
                    }
                }
            }
            frontier = next;
        }
        let seen = Rc::new(seen);
        self.c_seen
            .borrow_mut()
            .insert(module.to_string(), Rc::clone(&seen));
        seen
    }

    /// The module a C or C++ symbol is declared in.
    fn c_home<'s>(&self, symbol: &'s Symbol) -> Option<&'s str> {
        let mut end = symbol.qualified.len();
        loop {
            let prefix = &symbol.qualified[..end];
            if self.c_modules.contains(prefix) {
                return Some(prefix);
            }
            end = prefix.rfind("::")?;
        }
    }

    /// Whether code in `module` can name `symbol`: it is in the module or in
    /// a header the module includes, and not private to another file.
    fn c_sees(&self, module: &str, symbol: &Symbol) -> bool {
        let Some(home) = self.c_home(symbol) else {
            return false;
        };
        if home == module {
            return true;
        }
        symbol.visibility == Visibility::Public && self.c_seen(module).contains_key(home)
    }

    /// Resolve a name written in a C or C++ module. The enclosing scopes of
    /// `from` come first (the class, then the module), then whatever the
    /// module sees, the nearest header first. A name that two headers at the
    /// same distance both declare names nothing.
    fn lookup_c(
        &self,
        path: &[String],
        module: &str,
        from: Option<&str>,
        want: Want,
    ) -> Option<&'a Symbol> {
        if want == Want::Module {
            return self
                .symbols
                .get(path.join("::").as_str())
                .filter(|s| s.kind == SymbolKind::Module)
                .copied();
        }
        let mut path = path;
        // `ns::f` names `f`: namespaces are no part of a symbol's name, but
        // `std::` is nobody's here.
        while path.len() > 1 && self.c_namespaces.contains(&path[0]) {
            path = &path[1..];
        }
        let name = path.last()?;
        let accepts = |s: &Symbol| match want {
            Want::Type => s.kind.is_type() || s.kind == SymbolKind::TypeAlias,
            Want::Call => {
                matches!(
                    s.kind,
                    SymbolKind::Function | SymbolKind::Method | SymbolKind::Macro
                ) || s.kind.is_type()
            }
            Want::Value => !matches!(s.kind, SymbolKind::Module),
            Want::Module => false,
        };
        let tail = path.join("::");
        if let Some(from) = from {
            let floor = module.split("::").count();
            let mut scope: Vec<&str> = from.split("::").collect();
            scope.pop();
            while scope.len() >= floor {
                let candidate = format!("{}::{tail}", scope.join("::"));
                if let Some(found) = self.symbols.get(candidate.as_str())
                    && accepts(found)
                {
                    return Some(found);
                }
                scope.pop();
            }
        }
        let suffix = format!("::{tail}");
        let seen = self.c_seen(module);
        let mut best: Option<(u8, &'a Symbol)> = None;
        let mut tie = false;
        for symbol in self.by_name.get(name.as_str())? {
            if !Language::from_path(&symbol.file).is_c_family()
                || !accepts(symbol)
                || !symbol.qualified.ends_with(&suffix)
            {
                continue;
            }
            // A bare name is a method only inside its own class.
            if path.len() == 1 && symbol.kind == SymbolKind::Method {
                continue;
            }
            let Some(home) = self.c_home(symbol) else {
                continue;
            };
            let Some(&depth) = seen.get(home) else {
                continue;
            };
            if home != module && symbol.visibility != Visibility::Public {
                continue;
            }
            match best {
                Some((d, b)) if d < depth || (d == depth && b.qualified == symbol.qualified) => {}
                Some((d, _)) if d == depth => tie = true,
                _ => {
                    best = Some((depth, symbol));
                    tie = false;
                }
            }
        }
        best.filter(|_| !tie).map(|(_, s)| s)
    }

    /// The function a call of `symbol` runs: a constructor for a type, the
    /// function or macro itself.
    fn c_callee(&self, symbol: &'a Symbol) -> Option<&'a Symbol> {
        if symbol.kind.is_type() {
            return self
                .symbols
                .get(format!("{}::{}", symbol.qualified, symbol.name).as_str())
                .copied()
                .filter(|s| s.kind == SymbolKind::Method);
        }
        Some(symbol)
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
            if let Some(globs) = self.globs.get(&module) {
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

    /// The segments that follow each prefix of the paths the resolver knows.
    fn follows(&self) -> &Follows {
        self.follows.get_or_init(|| {
            let mut map: HashMap<String, HashSet<String>> = HashMap::new();
            let paths = self
                .symbols
                .keys()
                .copied()
                .chain(self.imports.keys().map(String::as_str))
                .chain(self.globs.keys().map(String::as_str));
            let mut ambiguous = Vec::new();
            for path in paths {
                if is_ambiguous(path) {
                    ambiguous.push(path.to_string());
                }
                for (end, _) in path.match_indices("::") {
                    let rest = &path[end + 2..];
                    let next = rest.split("::").next().unwrap_or("");
                    map.entry(path[..end].to_string())
                        .or_default()
                        .insert(next.to_string());
                }
            }
            for (module, aliases) in &self.imports {
                let next = map.entry(module.clone()).or_default();
                next.extend(aliases.keys().cloned());
            }
            Follows {
                next: map,
                ambiguous,
            }
        })
    }

    /// Whether the glob target `g` may provide a name that no symbol, import
    /// or glob below it shows: some module on the way to it imports or
    /// globs there, so `g` can lead anywhere.
    fn leads_anywhere(&self, g: &[String]) -> bool {
        let mut prefix = String::new();
        for (j, segment) in g.iter().enumerate() {
            if j > 0 && !self.is_opaque(&prefix) {
                if self.globs.contains_key(&prefix) {
                    return true;
                }
                if self
                    .imports
                    .get(&prefix)
                    .is_some_and(|aliases| aliases.contains_key(segment))
                {
                    return true;
                }
            }
            if j > 0 {
                prefix.push_str("::");
            }
            prefix.push_str(segment);
        }
        false
    }

    /// Index the glob targets of `module`: which first segments each can
    /// provide, itself and through the globs it has in turn. A target that
    /// cannot be told is `open`.
    fn build_glob_index(&self, globs: &[Vec<String>]) -> GlobIndex {
        let comps: Vec<Rc<Comp>> = globs.iter().map(|g| self.provided(g)).collect();
        if comps.len() <= FEW_GLOBS {
            return GlobIndex::Few(comps);
        }
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        // The group of each component; none for a component that may provide
        // any name.
        let mut group_of: HashMap<*const Comp, Option<usize>> = HashMap::new();
        let mut open = Vec::new();
        let room = self.index_room.get();
        let mut stored = 0;
        for (position, comp) in comps.iter().enumerate() {
            if let Some(found) = group_of.get(&Rc::as_ptr(comp)) {
                match found {
                    Some(group) => groups[*group].push(position),
                    None => open.push(position),
                }
                continue;
            }
            let names = match comp.closure(room - stored) {
                Closure::Names(names) => names,
                Closure::Open => {
                    group_of.insert(Rc::as_ptr(comp), None);
                    open.push(position);
                    continue;
                }
                Closure::TooMany => return GlobIndex::Few(comps),
            };
            let group = groups.len();
            group_of.insert(Rc::as_ptr(comp), Some(group));
            groups.push(vec![position]);
            stored += names.len();
            for name in names {
                by_name.entry(name).or_default().push(group);
            }
        }
        self.index_room.set(room - stored);
        #[cfg(test)]
        self.index_entries.set(self.index_entries.get() + stored);
        GlobIndex::Many {
            by_name,
            groups,
            open,
        }
    }

    /// The globs of the module a glob target names, with each target once.
    fn glob_successors(&self, target: &[String]) -> &[Vec<String>] {
        let key = target.join("::");
        if self.is_opaque(&key) {
            return &[];
        }
        self.globs.get(&key).map_or(&[][..], Vec::as_slice)
    }

    /// Whether nothing can be said about what the glob target `target`
    /// provides: it is no real path, its own text or the text of a path
    /// below it is ambiguous, or a module on the way to it imports or globs.
    fn is_unknown(&self, target: &[String]) -> bool {
        let key = target.join("::");
        target.is_empty()
            || is_ambiguous(&key)
            || self
                .follows()
                .ambiguous
                .iter()
                .any(|path| path.starts_with(&key))
            || self.leads_anywhere(target)
    }

    /// The component of globs that the target `target` is in. The graph
    /// below the target is split into components once (Tarjan's algorithm,
    /// iterative), and each component is kept for every target in it.
    fn provided(&self, target: &[String]) -> Rc<Comp> {
        if let Some(found) = self.provided.borrow().get(target) {
            return Rc::clone(found);
        }
        struct Node {
            path: Vec<String>,
            next: usize,
            index: usize,
            low: usize,
            on_stack: bool,
        }
        #[derive(Default)]
        struct Walk {
            nodes: Vec<Node>,
            ids: HashMap<Vec<String>, usize>,
            stack: Vec<usize>,
            calls: Vec<usize>,
        }
        impl Walk {
            fn enter(&mut self, path: &[String]) {
                let id = self.nodes.len();
                self.nodes.push(Node {
                    path: path.to_vec(),
                    next: 0,
                    index: id,
                    low: id,
                    on_stack: true,
                });
                self.ids.insert(path.to_vec(), id);
                self.stack.push(id);
                self.calls.push(id);
            }
        }
        let mut walk = Walk::default();
        walk.enter(target);
        while let Some(&v) = walk.calls.last() {
            let successors = self.glob_successors(&walk.nodes[v].path);
            if let Some(w_path) = successors.get(walk.nodes[v].next) {
                walk.nodes[v].next += 1;
                if self.provided.borrow().contains_key(w_path.as_slice()) {
                    continue;
                }
                match walk.ids.get(w_path.as_slice()).copied() {
                    Some(w) if walk.nodes[w].on_stack => {
                        walk.nodes[v].low = walk.nodes[v].low.min(walk.nodes[w].index);
                    }
                    Some(_) => {}
                    None => walk.enter(w_path),
                }
                continue;
            }
            walk.calls.pop();
            if let Some(&parent) = walk.calls.last() {
                walk.nodes[parent].low = walk.nodes[parent].low.min(walk.nodes[v].low);
            }
            if walk.nodes[v].low != walk.nodes[v].index {
                continue;
            }
            let mut members: Vec<usize> = Vec::new();
            while let Some(m) = walk.stack.pop() {
                walk.nodes[m].on_stack = false;
                members.push(m);
                if m == v {
                    break;
                }
            }
            let paths: HashSet<&[String]> = members
                .iter()
                .map(|&m| walk.nodes[m].path.as_slice())
                .collect();
            self.finish_component(&paths);
        }
        Rc::clone(&self.provided.borrow()[target])
    }

    /// Record the component of globs that is made of the targets `members`,
    /// which lead to components that are recorded already.
    fn finish_component(&self, members: &HashSet<&[String]>) {
        let follows = self.follows();
        let mut own: HashSet<String> = HashSet::new();
        let mut open = false;
        let mut links: Vec<Rc<Comp>> = Vec::new();
        let mut linked: HashSet<*const Comp> = HashSet::new();
        for path in members {
            if let Some(next) = follows.next.get(&path.join("::")) {
                own.extend(next.iter().cloned());
            }
            open |= self.is_unknown(path);
            for successor in self.glob_successors(path) {
                if members.contains(successor.as_slice()) {
                    continue;
                }
                let comp = Rc::clone(&self.provided.borrow()[successor.as_slice()]);
                if linked.insert(Rc::as_ptr(&comp)) {
                    links.push(comp);
                }
            }
        }
        let mut comp = Comp {
            own,
            open,
            links,
            all: None,
        };
        if !comp.open && comp.links.len() > 1 {
            // The union holds the component's own names too, and nothing
            // follows the links of a component that holds it.
            match comp.closure(self.index_room.get()) {
                Closure::Names(all) => {
                    self.index_room.set(self.index_room.get() - all.len());
                    comp.all = Some(all);
                }
                Closure::Open | Closure::TooMany => comp.open = true,
            }
            comp.own.clear();
            comp.links.clear();
        } else if comp.open {
            comp.own.clear();
            comp.links.clear();
        }
        #[cfg(test)]
        self.index_entries.set(
            self.index_entries.get() + comp.own.len() + comp.all.as_ref().map_or(0, |a| a.len()),
        );
        let comp = Rc::new(comp);
        let mut memo = self.provided.borrow_mut();
        for path in members {
            memo.insert(path.to_vec(), Rc::clone(&comp));
        }
    }

    /// The positions, ascending, of the glob targets of `module` that can
    /// resolve a path that starts with `first`: every other target gives
    /// nothing, so the search skips it.
    fn glob_positions(&self, module: &str, first: &str, globs: &[Vec<String>]) -> Vec<usize> {
        #[cfg(test)]
        if self.all_globs.get() {
            return (0..globs.len()).collect();
        }
        let cached = self.glob_index.borrow().get(module).cloned();
        let index = cached.unwrap_or_else(|| {
            let built = Rc::new(self.build_glob_index(globs));
            self.glob_index
                .borrow_mut()
                .insert(module.to_string(), Rc::clone(&built));
            built
        });
        // A name with a colon in it cannot be told from a path.
        if first.contains(':') {
            return (0..globs.len()).collect();
        }
        let (by_name, groups, open) = match &*index {
            GlobIndex::Few(comps) => {
                return comps
                    .iter()
                    .enumerate()
                    .filter(|(_, comp)| comp.provides(first))
                    .map(|(position, _)| position)
                    .collect();
            }
            GlobIndex::Many {
                by_name,
                groups,
                open,
            } => (by_name, groups, open),
        };
        let mut positions: Vec<usize> = open.clone();
        for &group in by_name.get(first).map_or(&[][..], Vec::as_slice) {
            positions.extend(&groups[group]);
        }
        positions.sort_unstable();
        positions
    }

    /// Resolve a path as written at a use site inside `module`.
    pub fn lookup(
        &self,
        path: &[String],
        module: &str,
        self_type: Option<&str>,
    ) -> Option<&'a Symbol> {
        if self.c_modules.contains(module) {
            return self
                .lookup_c(path, module, None, Want::Module)
                .or_else(|| self.lookup_c(path, module, None, Want::Value));
        }
        let abs = self.absolutize(path, module, self_type)?;
        let explicit = matches!(path[0].as_str(), "crate" | "self" | "super" | "Self");
        if explicit {
            return self.resolve_abs(&abs, 0);
        }
        if self.csharp_modules.contains(module) {
            return self.lookup_csharp(path, module);
        }
        let mut candidates: Vec<Vec<String>> = Vec::new();
        if let Some(target) = self.imports.get(module).and_then(|m| m.get(&path[0])) {
            let mut c = target.clone();
            c.extend(path[1..].iter().cloned());
            candidates.push(c);
        }
        let mut local: Vec<String> = module.split("::").map(str::to_string).collect();
        local.extend(path.iter().cloned());
        candidates.push(local);
        if self.crate_names.contains(path[0].as_str()) {
            candidates.push(path.to_vec());
        }
        if let Some(found) = candidates.iter().find_map(|c| self.resolve_abs(c, 0)) {
            return Some(found);
        }
        let globs = self.globs.get(module)?;
        for p in self.glob_positions(module, &path[0], globs) {
            #[cfg(test)]
            self.glob_steps.set(self.glob_steps.get() + 1);
            let mut c = globs[p].clone();
            c.extend(path.iter().cloned());
            if let Some(found) = self.resolve_abs(&c, 0) {
                return Some(found);
            }
        }
        None
    }

    /// [`Self::lookup`] for code in a C# namespace. A name there is a symbol
    /// at the place its alias, its namespace, a namespace around it or a
    /// `using` gives, so each candidate is one direct lookup.
    fn lookup_csharp(&self, path: &[String], module: &str) -> Option<&'a Symbol> {
        let tail = path.join("::");
        let direct = |prefix: &str| {
            let name = if prefix.is_empty() {
                tail.clone()
            } else {
                format!("{prefix}::{tail}")
            };
            self.symbols.get(name.as_str()).copied()
        };
        if let Some(target) = self.imports.get(module).and_then(|m| m.get(&path[0])) {
            let mut c = target.clone();
            c.extend(path[1..].iter().cloned());
            if let Some(found) = self.symbols.get(c.join("::").as_str()) {
                return Some(found);
            }
        }
        direct(module)
            .or_else(|| {
                self.crate_names
                    .contains(path[0].as_str())
                    .then(|| direct(""))
                    .flatten()
            })
            .or_else(|| {
                self.globs
                    .get(module)?
                    .iter()
                    .find_map(|g| direct(&g.join("::")))
            })
    }

    /// [`Self::lookup`], then the scopes enclosing `from`: an item declared
    /// inside a function is visible to the code around it.
    pub fn lookup_from(
        &self,
        path: &[String],
        module: &str,
        self_type: Option<&str>,
        from: &str,
    ) -> Option<&'a Symbol> {
        if self.c_modules.contains(module) {
            return self.lookup_c(path, module, Some(from), Want::Value);
        }
        if let Some(found) = self.lookup(path, module, self_type) {
            return Some(found);
        }
        if matches!(path[0].as_str(), "crate" | "self" | "super" | "Self") {
            return None;
        }
        let mut scope: Vec<&str> = from.split("::").collect();
        let floor = module.split("::").count();
        while scope.len() > floor {
            // A class body is not a scope for the code inside its methods:
            // a bare name there never means a sibling member. In C# it does
            // for the parts of a partial type, which the parser of one file
            // cannot see, but never for a constructor, which is named like
            // its class.
            let class = self.symbols.get(scope.join("::").as_str()).filter(|s| {
                matches!(s.kind, SymbolKind::Class | SymbolKind::Interface)
                    // A Go type is no scope either: a bare name in a method is
                    // a function of the package, never a sibling method.
                    || (s.kind.is_type() && Language::from_path(&s.file) == Language::Go)
            });
            let csharp = class.is_some_and(|s| Language::from_path(&s.file) == Language::CSharp);
            if class.is_some() && !csharp {
                scope.pop();
                continue;
            }
            let mut candidate: Vec<String> = scope.iter().map(|s| s.to_string()).collect();
            candidate.extend(path.iter().cloned());
            let class_name = scope.last().copied();
            if let Some(found) = self.resolve_abs(&candidate, 0)
                && !(csharp
                    && found.kind == SymbolKind::Method
                    && Some(found.name.as_str()) == class_name)
            {
                return Some(found);
            }
            scope.pop();
        }
        None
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

    /// Whether code in `module` can reach the crate `symbol` is declared in:
    /// its own crate, or one its manifest depends on. A crate no manifest
    /// describes reaches every crate.
    fn reaches(&self, module: &str, symbol: &Symbol) -> bool {
        let from = module.split("::").next().unwrap_or("");
        let to = symbol.qualified.split("::").next().unwrap_or("");
        from == to
            || self
                .crate_deps
                .get(from)
                .is_none_or(|deps| deps.contains(to))
    }

    /// Fall back to matching by bare name when path resolution fails.
    ///
    /// A name that only one method has is taken to mean it, unless the caller
    /// cannot see that method: a call such as `request.header(..)` on a type
    /// from a dependency must not bind to a private `header` elsewhere, and
    /// gpui's `div().size(..)` must not bind to a `size` in a crate the
    /// caller's crate does not depend on. When
    /// several methods share the name, a Rust caller gets the one declared in
    /// its own module, if there is just one. With `private_here`, the name is
    /// common enough that only a private method of the caller's own module is
    /// taken.
    ///
    /// Outside Rust and the C family nothing here depends on the caller's
    /// module but its crate, and `accept` is the same for every call, so one
    /// answer serves each name, language and crate.
    fn by_bare_name(
        &self,
        name: &str,
        module: &str,
        language: Language,
        accept: impl Fn(&Symbol) -> bool,
        private_here: bool,
    ) -> Option<(&'a Symbol, Confidence)> {
        if language == Language::Rust || language.is_c_family() {
            return self.scan_bare_name(name, module, language, accept, private_here);
        }
        let krate = module.split("::").next().unwrap_or("");
        let key = (name.to_string(), language, krate.to_string(), private_here);
        if let Some(found) = self.bare_names.borrow().get(&key) {
            return *found;
        }
        let found = self.scan_bare_name(name, module, language, accept, private_here);
        self.bare_names.borrow_mut().insert(key, found);
        found
    }

    fn scan_bare_name(
        &self,
        name: &str,
        module: &str,
        language: Language,
        accept: impl Fn(&Symbol) -> bool,
        private_here: bool,
    ) -> Option<(&'a Symbol, Confidence)> {
        let rust = language == Language::Rust;
        let visible = |s: &Symbol| !rust || (visible_from(s, module) && self.reaches(module, s));
        let only = |found: Vec<&'a Symbol>| (found.len() == 1).then(|| found[0]);
        // A name never matches a symbol written in another language, Java
        // and Kotlin included: a receiver of unknown type calls `readLine`
        // or `add` of the platform far more often than a method of the other
        // language. Paths and imports do cross between the two.
        let named = self.by_name.get(name)?;
        #[cfg(test)]
        self.bare_scanned.set(self.bare_scanned.get() + named.len());
        let all: Vec<&Symbol> = named
            .iter()
            .copied()
            .filter(|s| {
                accept(s)
                    && same_language(Language::from_path(&s.file), language)
                    && (!language.is_c_family() || self.c_sees(module, s))
            })
            .collect();
        let here = |found: &[&'a Symbol], private: bool| {
            only(
                found
                    .iter()
                    .copied()
                    .filter(|s| rust && home_module(s) == module && visible(s))
                    .filter(|s| !private || s.visibility == Visibility::Private)
                    .collect(),
            )
        };
        if private_here {
            return here(&all, true).map(|s| (s, Confidence::Low));
        }
        if all.len() == 1 {
            return visible(all[0]).then(|| (all[0], Confidence::Medium));
        }
        let krate = module.split("::").next().unwrap_or("");
        let prefix = format!("{krate}::");
        let same: Vec<&Symbol> = all
            .into_iter()
            .filter(|s| s.qualified.starts_with(&prefix))
            .collect();
        if same.len() == 1 {
            return visible(same[0]).then(|| (same[0], Confidence::Low));
        }
        // `page.id()` in `doc_view` means `doc_view::Page::id` sooner than a
        // `tray::Command::id`.
        here(&same, false).map(|s| (s, Confidence::Low))
    }

    /// Build every edge for the repository.
    pub fn resolve(&self, files: &[(String, ParsedFile)]) -> Resolved {
        // Each edge once, with the place of the first call it stands for.
        let mut edges: BTreeMap<(String, String, EdgeKind, Confidence), u32> = BTreeMap::new();
        let mut external: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
        // `at` is where a call stands in its file, and 0 for what is no call.
        let mut add = |src: String, dst: String, kind: EdgeKind, conf: Confidence, at: u32| {
            if src != dst {
                edges
                    .entry((src, dst, kind, conf))
                    .and_modify(|first| *first = (*first).min(at))
                    .or_insert(at);
            }
        };
        let callable = |k: SymbolKind| matches!(k, SymbolKind::Function | SymbolKind::Method);

        for (file, parsed) in files {
            let language = Language::from_path(file);
            for u in &parsed.uses {
                match self.lookup(&u.path, &u.scope, None) {
                    Some(target) => add(
                        file_node(file),
                        file_node(&target.file),
                        EdgeKind::Imports,
                        Confidence::High,
                        0,
                    ),
                    None => {
                        let first = u.path[0].as_str();
                        let relative = !matches!(first, "crate" | "self" | "super");
                        let local_module = self
                            .symbols
                            .contains_key(format!("{}::{first}", u.scope).as_str());
                        if relative
                            && !local_module
                            && !self.crate_names.contains(first)
                            && !TOOLCHAIN_CRATES.contains(&first)
                        {
                            let taken = if language == Language::Rust {
                                let mut taken = u.path[1..].join("::");
                                if u.glob {
                                    if !taken.is_empty() {
                                        taken.push_str("::");
                                    }
                                    taken.push('*');
                                }
                                taken
                            } else {
                                u.external.clone()
                            };
                            let names = external
                                .entry((file.clone(), first.to_string()))
                                .or_default();
                            if !taken.is_empty() {
                                names.insert(taken);
                            }
                        }
                    }
                }
            }

            for m in &parsed.mods {
                let child = format!("{}::{}", m.parent, m.name);
                if self.symbols.contains_key(child.as_str()) {
                    add(
                        m.parent.clone(),
                        child,
                        EdgeKind::Declares,
                        Confidence::High,
                        0,
                    );
                }
            }

            for i in &parsed.impls {
                let Some(trait_path) = &i.trait_path else {
                    continue;
                };
                let (ty, tr) = if self.c_modules.contains(&i.module) {
                    (
                        self.lookup_c(&i.type_path, &i.module, None, Want::Type),
                        self.lookup_c(trait_path, &i.module, None, Want::Type),
                    )
                } else {
                    (
                        self.lookup(&i.type_path, &i.module, None),
                        self.lookup(trait_path, &i.module, None),
                    )
                };
                if let (Some(ty), Some(tr)) = (ty, tr) {
                    add(
                        ty.qualified.clone(),
                        tr.qualified.clone(),
                        EdgeKind::Implements,
                        Confidence::High,
                        0,
                    );
                }
            }

            for c in &parsed.calls {
                let self_type = c.self_type.as_deref();
                let name = c.path.last().map(String::as_str).unwrap_or("");
                let hit = if c.method {
                    self_type
                        .and_then(|t| self.symbols.get(format!("{t}::{name}").as_str()))
                        .map(|s| (*s, Confidence::Medium))
                        .or_else(|| {
                            // On a receiver of unknown type, a common name
                            // nearly always means a standard library method.
                            let common = COMMON_METHODS.contains(&name)
                                || COMMON_CSHARP_METHODS.contains(&name)
                                || COMMON_GO_METHODS.contains(&name)
                                || COMMON_KOTLIN_METHODS.contains(&name)
                                || (language.is_c_family() && COMMON_C_METHODS.contains(&name));
                            self.by_bare_name(
                                name,
                                &c.module,
                                language,
                                |s| {
                                    s.kind == SymbolKind::Method
                                        || (s.kind == SymbolKind::Function
                                            && s.attrs.iter().any(|a| a == EXTENSION_ATTR))
                                },
                                common,
                            )
                            .map(|(s, _)| (s, Confidence::Low))
                        })
                } else {
                    // A path that does not resolve names something outside the
                    // repository (std, a dependency, a closure); never guess.
                    if self.c_modules.contains(&c.module) {
                        self.lookup_c(&c.path, &c.module, Some(&c.caller), Want::Call)
                            .and_then(|s| self.c_callee(s))
                            .map(|s| (s, Confidence::High))
                    } else {
                        self.lookup_from(&c.path, &c.module, self_type, &c.caller)
                            .filter(|s| callable(s.kind))
                            .map(|s| (s, Confidence::High))
                    }
                };
                if let Some((target, conf)) = hit {
                    add(
                        c.caller.clone(),
                        target.qualified.clone(),
                        EdgeKind::Calls,
                        conf,
                        c.at,
                    );
                }
            }

            for v in &parsed.value_refs {
                let Some(target) =
                    self.lookup_from(&v.path, &v.module, v.self_type.as_deref(), &v.from)
                else {
                    continue;
                };
                let kind = match target.kind {
                    // A function-like macro named in code is a call of it.
                    SymbolKind::Macro if Language::from_path(&target.file).is_c_family() => {
                        if v.call {
                            EdgeKind::Calls
                        } else {
                            EdgeKind::References
                        }
                    }
                    k if callable(k) && v.call => EdgeKind::Calls,
                    // A function named without being called is passed as a
                    // value; a constant or static is read.
                    k if callable(k) => EdgeKind::References,
                    SymbolKind::Const | SymbolKind::Static => EdgeKind::References,
                    k if k.is_type() => EdgeKind::References,
                    _ => continue,
                };
                let at = if kind == EdgeKind::Calls { v.at } else { 0 };
                add(
                    v.from.clone(),
                    target.qualified.clone(),
                    kind,
                    Confidence::High,
                    at,
                );
            }

            for r in &parsed.type_refs {
                let hit = if self.c_modules.contains(&r.module) {
                    self.lookup_c(&r.path, &r.module, Some(&r.from), Want::Type)
                } else {
                    self.lookup_from(&r.path, &r.module, None, &r.from)
                }
                .filter(|s| s.kind.is_type() || s.kind == SymbolKind::TypeAlias)
                .map(|s| (s, Confidence::High));
                if let Some((target, conf)) = hit {
                    add(
                        r.from.clone(),
                        target.qualified.clone(),
                        EdgeKind::References,
                        conf,
                        0,
                    );
                }
            }
        }

        Resolved {
            edges: edges
                .into_iter()
                .map(|((src, dst, kind, confidence), site)| Edge {
                    src,
                    dst,
                    kind,
                    confidence,
                    site,
                })
                .collect(),
            external_uses: external
                .into_iter()
                .map(|((file, krate), names)| ExternalUse {
                    file,
                    krate,
                    names: leaves(names),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rust::UseImport;
    use std::path::Path;

    fn symbol(qualified: &str, kind: SymbolKind, file: &str) -> Symbol {
        Symbol {
            qualified: qualified.to_string(),
            name: qualified.rsplit("::").next().unwrap().to_string(),
            kind,
            visibility: Visibility::Public,
            file: file.to_string(),
            start_line: 1,
            end_line: 1,
            signature: String::new(),
            doc: String::new(),
            parent: None,
            attrs: Vec::new(),
        }
    }

    fn path(text: &str) -> Vec<String> {
        text.split("::").map(str::to_string).collect()
    }

    /// Symbols and `use` lines to build a resolver from.
    #[derive(Default)]
    struct World {
        symbols: Vec<Symbol>,
        uses: Vec<UseImport>,
    }

    impl World {
        /// A module with a function for each of `names`.
        fn module(&mut self, qualified: &str, names: &[&str]) {
            self.symbols
                .push(symbol(qualified, SymbolKind::Module, "lib/x.ts"));
            for name in names {
                self.symbols.push(symbol(
                    &format!("{qualified}::{name}"),
                    SymbolKind::Function,
                    "lib/x.ts",
                ));
            }
        }

        fn use_line(&mut self, scope: &str, target: &str, alias: &str, glob: bool) {
            self.uses.push(UseImport {
                scope: scope.to_string(),
                path: path(target),
                alias: alias.to_string(),
                glob,
                public: true,
                external: String::new(),
            });
        }

        fn glob(&mut self, scope: &str, target: &str) {
            self.use_line(scope, target, "", true);
        }

        fn import(&mut self, scope: &str, alias: &str, target: &str) {
            self.use_line(scope, target, alias, false);
        }

        fn resolver(&self) -> Resolver<'_> {
            let files = vec![(
                "lib/x.ts".to_string(),
                ParsedFile {
                    uses: self.uses.clone(),
                    ..ParsedFile::default()
                },
            )];
            Resolver::new(&self.symbols, &files, ["lib"])
        }
    }

    /// What `lookup`, `lookup_from` and `resolve_abs` answer with every glob
    /// target visited and with the index, for each name written in each
    /// module; the answers must be the same. Returns how many lookups found
    /// a symbol.
    fn assert_same_answers(world: &World, extra: &[&str]) -> usize {
        let r = world.resolver();
        let mut modules: BTreeSet<String> = world.uses.iter().map(|u| u.scope.clone()).collect();
        // An extra with `::` is a path to try; any other is a name.
        let mut names: BTreeSet<String> = extra
            .iter()
            .filter(|s| !s.contains("::"))
            .map(|s| s.to_string())
            .collect();
        names.insert("nothing_is_named_this".to_string());
        for s in &world.symbols {
            names.insert(s.name.clone());
            if let Some((module, _)) = s.qualified.rsplit_once("::") {
                modules.insert(module.to_string());
            }
        }
        let both = |ask: &dyn Fn(&Resolver<'_>) -> Option<String>| {
            r.all_globs.set(true);
            let all = ask(&r);
            r.all_globs.set(false);
            let indexed = ask(&r);
            (all, indexed)
        };
        let mut found = 0;
        let mut paths: Vec<Vec<String>> = names.iter().map(|n| vec![n.clone()]).collect();
        paths.extend(world.symbols.iter().map(|s| path(&s.qualified)));
        paths.extend(world.uses.iter().map(|u| u.path.clone()));
        paths.extend(extra.iter().filter(|s| s.contains("::")).map(|s| path(s)));
        for module in &modules {
            for p in &paths {
                let (all, indexed) =
                    both(&|r| r.lookup(p, module, None).map(|s| s.qualified.clone()));
                assert_eq!(all, indexed, "lookup of {p:?} in {module}");
                found += usize::from(all.is_some());
                let (all, indexed) = both(&|r| {
                    r.lookup_from(p, module, None, &format!("{module}::inner"))
                        .map(|s| s.qualified.clone())
                });
                assert_eq!(all, indexed, "lookup_from of {p:?} in {module}");
            }
            for name in &names {
                let mut segs = path(module);
                segs.push(name.clone());
                let (all, indexed) =
                    both(&|r| r.resolve_abs(&segs, 0).map(|s| s.qualified.clone()));
                assert_eq!(all, indexed, "resolve_abs of {segs:?}");
            }
        }
        found
    }

    fn found(world: &World, module: &str, name: &str) -> Option<String> {
        let r = world.resolver();
        r.lookup(&[name.to_string()], module, None)
            .map(|s| s.qualified.clone())
    }

    #[test]
    fn one_barrel_gives_the_same_answers() {
        let mut w = World::default();
        w.module("lib::index", &[]);
        for m in ["a", "b", "c"] {
            w.module(&format!("lib::{m}"), &[&format!("f{m}"), "shared"]);
            w.glob("lib::index", &format!("lib::{m}"));
        }
        w.module("lib::app", &[]);
        w.import("lib::app", "fb", "lib::index::fb");
        w.import("lib::app", "shared", "lib::index::shared");
        assert!(assert_same_answers(&w, &[]) > 10);
        assert_eq!(found(&w, "lib::app", "fb").as_deref(), Some("lib::b::fb"));
        // The first target by position that defines the name wins.
        assert_eq!(
            found(&w, "lib::app", "shared").as_deref(),
            Some("lib::a::shared")
        );
    }

    #[test]
    fn a_barrel_of_barrels_gives_the_same_answers() {
        let mut w = World::default();
        w.module("lib::index", &[]);
        for d in 0..3 {
            w.module(&format!("lib::d{d}::index"), &[]);
            w.glob("lib::index", &format!("lib::d{d}::index"));
            for m in 0..3 {
                let module = format!("lib::d{d}::m{m}");
                w.module(&module, &[&format!("f{d}{m}")]);
                w.glob(&format!("lib::d{d}::index"), &module);
            }
        }
        w.module("lib::app", &[]);
        w.import("lib::app", "f21", "lib::index::f21");
        w.import("lib::app", "f00", "lib::index::f00");
        assert!(assert_same_answers(&w, &[]) > 10);
        assert_eq!(
            found(&w, "lib::app", "f21").as_deref(),
            Some("lib::d2::m1::f21")
        );
    }

    #[test]
    fn a_target_that_only_imports_the_name_provides_it() {
        let mut w = World::default();
        w.module("lib::index", &[]);
        w.module("lib::z", &["other"]);
        w.module("lib::a", &[]);
        w.module("lib::c", &["shared"]);
        w.import("lib::a", "shared", "lib::c::shared");
        w.glob("lib::index", "lib::z");
        w.glob("lib::index", "lib::a");
        w.module("lib::app", &[]);
        w.import("lib::app", "shared", "lib::index::shared");
        assert!(assert_same_answers(&w, &[]) > 5);
        assert_eq!(
            found(&w, "lib::app", "shared").as_deref(),
            Some("lib::c::shared")
        );
    }

    #[test]
    fn barrels_in_a_cycle_give_the_same_answers() {
        let mut w = World::default();
        w.module("lib::p", &[]);
        w.module("lib::q", &["fq"]);
        w.module("lib::r", &["deep"]);
        w.glob("lib::p", "lib::q");
        w.glob("lib::q", "lib::p");
        w.glob("lib::q", "lib::r");
        w.module("lib::app", &[]);
        w.import("lib::app", "deep", "lib::p::deep");
        w.import("lib::app", "missing", "lib::p::missing");
        assert!(assert_same_answers(&w, &["missing"]) > 5);
        assert_eq!(
            found(&w, "lib::app", "deep").as_deref(),
            Some("lib::r::deep")
        );
        assert_eq!(found(&w, "lib::app", "missing"), None);
    }

    /// A chain of barrels, each a glob of the next, ending in a module that
    /// defines `deep`.
    fn chain(barrels: usize) -> World {
        let mut w = World::default();
        for i in 0..barrels {
            w.module(&format!("lib::b{i}"), &[]);
            let next = if i + 1 < barrels {
                format!("lib::b{}", i + 1)
            } else {
                "lib::end".to_string()
            };
            w.glob(&format!("lib::b{i}"), &next);
        }
        w.module("lib::end", &["deep"]);
        w.module("lib::app", &[]);
        w.import("lib::app", "deep", "lib::b0::deep");
        w
    }

    #[test]
    fn a_chain_of_barrels_stops_at_the_depth_limit() {
        let near = chain(MAX_REEXPORT_DEPTH - 1);
        assert!(assert_same_answers(&near, &[]) > 5);
        assert_eq!(
            found(&near, "lib::app", "deep").as_deref(),
            Some("lib::end::deep")
        );
        let far = chain(MAX_REEXPORT_DEPTH + 3);
        assert_same_answers(&far, &[]);
        assert_eq!(found(&far, "lib::app", "deep"), None);
    }

    #[test]
    fn rust_glob_imports_and_re_exports_give_the_same_answers() {
        let mut w = World::default();
        w.module("lib::a", &["f", "g"]);
        w.module("lib::b", &["h"]);
        w.module("lib::m", &["local"]);
        w.module("lib::api", &[]);
        w.glob("lib::m", "lib::a");
        w.glob("lib::m", "lib::b");
        w.glob("lib::api", "lib::m");
        w.module("lib::user", &[]);
        w.glob("lib::user", "lib::api");
        assert!(assert_same_answers(&w, &[]) > 10);
        assert_eq!(found(&w, "lib::user", "h").as_deref(), Some("lib::b::h"));
        assert_eq!(found(&w, "lib::m", "g").as_deref(), Some("lib::a::g"));
        assert_eq!(
            found(&w, "lib::m", "local").as_deref(),
            Some("lib::m::local")
        );
    }

    #[test]
    fn a_name_the_module_defines_beats_its_globs() {
        let mut w = World::default();
        w.module("lib::a", &["f"]);
        w.module("lib::m", &["f"]);
        w.glob("lib::m", "lib::a");
        assert!(assert_same_answers(&w, &[]) > 2);
        assert_eq!(found(&w, "lib::m", "f").as_deref(), Some("lib::m::f"));
    }

    #[test]
    fn a_target_behind_an_import_of_a_parent_gives_the_same_answers() {
        let mut w = World::default();
        w.module("lib::real::inner", &["x"]);
        w.module("lib::index", &[]);
        // `lib::pkg` names `lib::real`, so the target is `lib::real::inner`.
        w.import("lib", "pkg", "lib::real");
        w.glob("lib::index", "lib::pkg::inner");
        w.module("lib::other", &["y"]);
        w.glob("lib::index", "lib::other");
        assert!(assert_same_answers(&w, &[]) > 3);
        assert_eq!(
            found(&w, "lib::index", "x").as_deref(),
            Some("lib::real::inner::x")
        );
    }

    #[test]
    fn a_target_behind_a_glob_of_a_parent_gives_the_same_answers() {
        let mut w = World::default();
        w.module("lib::real::inner", &["x"]);
        w.module("lib::index", &[]);
        w.glob("lib", "lib::real");
        w.glob("lib::index", "lib::inner");
        assert!(assert_same_answers(&w, &[]) > 2);
        assert_eq!(
            found(&w, "lib::index", "x").as_deref(),
            Some("lib::real::inner::x")
        );
    }

    #[test]
    fn a_name_reached_through_a_submodule_of_a_target_gives_the_same_answers() {
        let mut w = World::default();
        w.module("lib::index", &[]);
        w.module("lib::real", &["x"]);
        w.module("lib::real2", &["y"]);
        w.module("lib::t::sub", &[]);
        w.module("lib::t::sub2", &[]);
        // An import and a glob inside a submodule of the target `lib::t`.
        w.import("lib::t::sub", "x", "lib::real::x");
        w.glob("lib::t::sub2", "lib::real2");
        w.glob("lib::index", "lib::other");
        w.glob("lib::index", "lib::t");
        w.module("lib::other", &["z"]);
        let extra = ["sub::x", "sub2::y", "sub", "sub2"];
        assert!(assert_same_answers(&w, &extra) > 3);
        let r = w.resolver();
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let hit = r.lookup(&path(&["sub", "x"]), "lib::index", None);
        assert_eq!(hit.map(|s| s.qualified.as_str()), Some("lib::real::x"));
        let hit = r.lookup(&path(&["sub2", "y"]), "lib::index", None);
        assert_eq!(hit.map(|s| s.qualified.as_str()), Some("lib::real2::y"));
    }

    #[test]
    fn an_opaque_go_or_kotlin_target_gives_the_same_answers() {
        for file in ["lib/x.go", "lib/x.kt"] {
            let mut w = World::default();
            w.module("lib::index", &[]);
            w.symbols.push(symbol("lib::pkg", SymbolKind::Module, file));
            w.symbols
                .push(symbol("lib::pkg::own", SymbolKind::Function, file));
            w.module("lib::real", &["x", "y"]);
            // Nothing is followed through the package.
            w.import("lib::pkg", "x", "lib::real::x");
            w.glob("lib::pkg", "lib::real");
            w.glob("lib::index", "lib::pkg");
            w.glob("lib::index", "lib::real");
            assert!(assert_same_answers(&w, &[]) > 3);
            let r = w.resolver();
            let at = |name: &str| {
                r.lookup(&[name.to_string()], "lib::index", None)
                    .map(|s| s.qualified.clone())
            };
            assert_eq!(at("own").as_deref(), Some("lib::pkg::own"));
            assert_eq!(at("y").as_deref(), Some("lib::real::y"));
        }
    }

    #[test]
    fn a_module_with_many_targets_gives_the_same_answers() {
        let mut w = World::default();
        w.module("lib::index", &[]);
        w.module("lib::app", &[]);
        for i in 0..FEW_GLOBS + 6 {
            let m = format!("lib::m{i}");
            w.module(&m, &[&format!("f{i}"), "shared"]);
            w.glob("lib::index", &m);
            w.import("lib::app", &format!("f{i}"), &format!("lib::index::f{i}"));
        }
        // A target that only imports, one behind an alias of a parent, one
        // that globs back (a cycle), and one that leads to a folder barrel.
        w.module("lib::imp", &[]);
        w.import("lib::imp", "viaimp", "lib::m3::f3");
        w.glob("lib::index", "lib::imp");
        w.import("lib", "pkg", "lib::real");
        w.module("lib::real::inner", &["deep"]);
        w.glob("lib::index", "lib::pkg::inner");
        w.glob("lib::m5", "lib::index");
        w.module("lib::folder", &[]);
        w.module("lib::folder::leaf", &["leafy"]);
        w.glob("lib::folder", "lib::folder::leaf");
        w.glob("lib::index", "lib::folder");
        w.import("lib::app", "shared", "lib::index::shared");
        w.import("lib::app", "viaimp", "lib::index::viaimp");
        w.import("lib::app", "deep", "lib::index::deep");
        w.import("lib::app", "leafy", "lib::index::leafy");
        assert!(assert_same_answers(&w, &["missing"]) > 20);
        for (name, wanted) in [
            ("shared", "lib::m0::shared"),
            ("viaimp", "lib::m3::f3"),
            ("deep", "lib::real::inner::deep"),
            ("leafy", "lib::folder::leaf::leafy"),
        ] {
            assert_eq!(found(&w, "lib::app", name).as_deref(), Some(wanted));
        }
        assert!(index_is_many(&w, "lib::index", "shared"));
    }

    /// Whether the index of `module`'s glob targets is the one by name, once
    /// `name` was looked up in it.
    fn index_is_many(world: &World, module: &str, name: &str) -> bool {
        let r = world.resolver();
        r.lookup(&[name.to_string()], module, None);
        matches!(
            r.glob_index.borrow().get(module).map(|index| &**index),
            Some(GlobIndex::Many { .. })
        )
    }

    /// Run `f` with room for `room` names in each resolver it makes.
    fn with_index_room<T>(room: usize, f: impl FnOnce() -> T) -> T {
        INDEX_ROOM.with(|r| r.set(Some(room)));
        let out = f();
        INDEX_ROOM.with(|r| r.set(None));
        out
    }

    /// A barrel of more than a few modules, two names each, and a module
    /// that imports one name of each through it.
    fn plain_barrel() -> World {
        let mut w = World::default();
        w.module("lib::index", &[]);
        w.module("lib::app", &[]);
        for i in 0..FEW_GLOBS + 6 {
            let m = format!("lib::m{i}");
            w.module(&m, &[&format!("f{i}"), &format!("g{i}")]);
            w.glob("lib::index", &m);
            w.import("lib::app", &format!("f{i}"), &format!("lib::index::f{i}"));
        }
        w
    }

    #[test]
    fn a_barrel_with_no_room_for_its_names_tests_each_target_and_answers_the_same() {
        let w = plain_barrel();
        assert!(index_is_many(&w, "lib::index", "f1"));
        with_index_room(FEW_GLOBS, || {
            assert!(!index_is_many(&w, "lib::index", "f1"));
            assert!(assert_same_answers(&w, &["missing"]) > FEW_GLOBS);
            let r = w.resolver();
            r.glob_steps.set(0);
            assert!(r.lookup(&["g3".to_string()], "lib::index", None).is_some());
            assert_eq!(r.glob_steps.get(), 1, "only the target that has the name");
            assert_eq!(r.index_room.get(), FEW_GLOBS, "nothing was stored");
        });
    }

    #[test]
    fn a_union_with_no_room_for_its_names_may_provide_any_name_and_answers_the_same() {
        let mut w = World::default();
        add_chain(&mut w, "c", 9);
        w.module("lib::top", &["topn"]);
        w.module("lib::left", &["leftn"]);
        w.module("lib::right", &["rightn"]);
        w.glob("lib::top", "lib::left");
        w.glob("lib::top", "lib::right");
        w.glob("lib::left", "lib::c0");
        w.glob("lib::right", "lib::c0");
        w.module("lib::app", &[]);
        w.glob("lib::app", "lib::top");
        let mut names = chain_names("c", 9);
        names.extend(["topn", "leftn", "rightn", "missing"].map(String::from));
        let with_room = answers_in_both_modes(&w, "lib::app", &names);
        with_index_room(2, || {
            assert_same_answers(&w, &[]);
            assert_eq!(answers_in_both_modes(&w, "lib::app", &names), with_room);
            let r = w.resolver();
            r.glob_steps.set(0);
            assert!(
                r.lookup(&["missing".to_string()], "lib::app", None)
                    .is_none()
            );
            assert!(r.glob_steps.get() > 0, "an open target is visited");
            assert_eq!(r.index_room.get(), 2, "nothing was stored");
        });
        let r = w.resolver();
        r.glob_steps.set(0);
        assert!(
            r.lookup(&["missing".to_string()], "lib::app", None)
                .is_none()
        );
        assert_eq!(r.glob_steps.get(), 0, "with room, no target is visited");
    }

    #[test]
    fn a_segment_with_a_colon_keeps_its_answers() {
        let mut w = World::default();
        w.module("lib::index", &[]);
        w.module("lib::a:", &["f"]);
        w.module("lib::b", &["g"]);
        w.glob("lib::index", "lib::a:");
        w.glob("lib::index", "lib::b");
        assert_same_answers(&w, &["f", "g"]);
        assert_eq!(found(&w, "lib::index", "g").as_deref(), Some("lib::b::g"));
    }

    #[test]
    fn a_namespace_that_is_opaque_keeps_its_answers() {
        let mut w = World::default();
        w.symbols
            .push(symbol("lib::ns", SymbolKind::Module, "lib/x.cs"));
        w.symbols
            .push(symbol("lib::ns::T", SymbolKind::Class, "lib/x.cs"));
        w.module("lib::index", &[]);
        w.glob("lib::index", "lib::ns");
        w.glob("lib::ns", "lib::index");
        assert_same_answers(&w, &["T"]);
    }

    /// The glob targets visited by `lookup` of each `(module, name)`.
    fn steps(r: &Resolver<'_>, asks: impl IntoIterator<Item = (String, String)>) -> usize {
        r.glob_steps.set(0);
        for (module, name) in asks {
            r.lookup(&[name], &module, None);
        }
        r.glob_steps.get()
    }

    /// `modules` modules, each importing the name of the next from the barrel
    /// `lib::index`, which globs all of them. With `folders`, the barrel
    /// globs a barrel for each folder of 100 modules instead.
    fn barrel_world(modules: usize, folders: bool, imports: bool) -> World {
        let mut w = World::default();
        w.module("lib::index", &[]);
        for i in 0..modules {
            let module = module_of(i, folders);
            if folders && i % 100 == 0 {
                let barrel = format!("lib::d{}::index", i / 100);
                w.module(&barrel, &[]);
                w.glob("lib::index", &barrel);
            }
            w.module(&module, &[&format!("f{i}")]);
            if folders {
                w.glob(&format!("lib::d{}::index", i / 100), &module);
            } else {
                w.glob("lib::index", &module);
            }
            if imports {
                let next = (i + 1) % modules;
                w.import(
                    &module,
                    &format!("f{next}"),
                    &format!("lib::index::f{next}"),
                );
            }
        }
        w
    }

    const BIG: usize = 20_000;

    fn module_of(i: usize, folders: bool) -> String {
        if folders {
            format!("lib::d{}::m{i}", i / 100)
        } else {
            format!("lib::m{i}")
        }
    }

    #[test]
    fn names_read_through_a_barrel_cost_a_few_steps_each() {
        for folders in [false, true] {
            let w = barrel_world(BIG, folders, true);
            let r = w.resolver();
            let asks = (0..BIG).map(|i| (module_of(i, folders), format!("f{}", (i + 1) % BIG)));
            let steps = steps(&r, asks.clone());
            assert!(steps <= 10 * BIG, "{steps} steps, folders: {folders}");
            // Every name is found.
            for (module, name) in asks.step_by(997) {
                assert!(r.lookup(&[name], &module, None).is_some());
            }
        }
    }

    #[test]
    fn the_lines_of_a_barrel_nobody_imports_cost_a_few_steps_each() {
        for folders in [false, true] {
            let w = barrel_world(BIG, folders, false);
            let r = w.resolver();
            r.glob_steps.set(0);
            let mut hits = 0;
            for u in w.uses.iter().filter(|u| u.scope.ends_with("index")) {
                hits += usize::from(r.lookup(&u.path, &u.scope, None).is_some());
            }
            assert_eq!(hits, BIG + if folders { BIG / 100 } else { 0 });
            let steps = r.glob_steps.get();
            assert!(steps <= 10 * BIG, "{steps} steps, folders: {folders}");
        }
    }

    #[test]
    fn modules_that_glob_one_prelude_store_each_name_a_few_times() {
        let modules = 2_000;
        let mut w = World::default();
        w.module("lib::prelude", &[]);
        for i in 0..modules {
            let child = format!("lib::a{i}");
            w.module(
                &child,
                &[&format!("f{i}"), &format!("g{i}"), &format!("h{i}")],
            );
            w.glob("lib::prelude", &child);
            let user = format!("lib::m{i}");
            w.module(&user, &[]);
            w.glob(&user, "lib::prelude");
        }
        let r = w.resolver();
        r.glob_steps.set(0);
        for i in 0..modules {
            let name = format!("g{}", (i + 1) % modules);
            let hit = r.lookup(&[name], &format!("lib::m{i}"), None);
            assert!(hit.is_some());
        }
        let symbols = 3 * modules;
        let entries = r.index_entries.get();
        assert!(entries <= 4 * (modules + symbols), "{entries} entries");
        let steps = r.glob_steps.get();
        assert!(steps <= 10 * modules, "{steps} steps");
    }

    #[test]
    fn a_package_and_its_submodules_that_glob_each_other_store_each_name_once() {
        let subs = 500;
        let per_sub = 20;
        let mut w = World::default();
        w.module("lib::pkg", &[]);
        w.module("lib::app", &[]);
        w.glob("lib::app", "lib::pkg");
        for i in 0..subs {
            let sub = format!("lib::pkg::s{i}");
            let names: Vec<String> = (0..per_sub).map(|k| format!("n{i}_{k}")).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            w.module(&sub, &names);
            w.glob("lib::pkg", &sub);
            w.glob(&sub, "lib::pkg");
        }
        let r = w.resolver();
        r.glob_steps.set(0);
        // A name of one of the first submodules: the search goes through the
        // cycle, as the full search does, and ends at the first target
        // that defines the name.
        for i in 0..3 {
            let hit = r.lookup(&[format!("n{i}_7")], "lib::app", None);
            assert_eq!(
                hit.map(|s| s.qualified.clone()),
                Some(format!("lib::pkg::s{i}::n{i}_7"))
            );
        }
        let names = subs * per_sub;
        let entries = r.index_entries.get();
        assert!(entries <= 4 * (subs + names), "{entries} entries");
        let steps = r.glob_steps.get();
        assert!(steps <= 10 * (subs + names), "{steps} steps");
    }

    #[test]
    fn a_chain_of_globs_costs_a_little_for_each_link() {
        let links = 10_000;
        let mut w = World::default();
        for i in 0..links {
            w.module(&format!("lib::m{i}"), &[&format!("f{i}")]);
            if i + 1 < links {
                w.glob(&format!("lib::m{i}"), &format!("lib::m{}", i + 1));
            }
        }
        let r = w.resolver();
        r.glob_steps.set(0);
        for i in 0..links - 3 {
            let hit = r.lookup(&[format!("f{}", i + 3)], &format!("lib::m{i}"), None);
            assert_eq!(
                hit.map(|s| s.qualified.clone()),
                Some(format!("lib::m{}::f{}", i + 3, i + 3))
            );
        }
        let entries = r.index_entries.get();
        assert!(entries <= 4 * (2 * links), "{entries} entries");
        let steps = r.glob_steps.get();
        assert!(steps <= 10 * links, "{steps} steps");
    }

    #[test]
    fn a_target_that_many_modules_glob_is_stored_once() {
        let modules = 2_000;
        let names: Vec<String> = (0..1_000).map(|k| format!("n{k}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut w = World::default();
        w.module("lib::shared", &names);
        for i in 0..modules {
            w.module(&format!("lib::m{i}"), &[]);
            w.glob(&format!("lib::m{i}"), "lib::shared");
            // Each module globs it twice.
            w.glob(&format!("lib::m{i}"), "lib::shared");
        }
        let r = w.resolver();
        r.glob_steps.set(0);
        for i in 0..modules {
            let hit = r.lookup(&[format!("n{}", i % 1_000)], &format!("lib::m{i}"), None);
            assert!(hit.is_some());
        }
        let entries = r.index_entries.get();
        assert!(entries <= 4 * (modules + names.len()), "{entries} entries");
        let steps = r.glob_steps.get();
        assert!(steps <= modules, "{steps} steps: the copy is not visited");
    }

    #[test]
    fn one_ambiguous_path_leaves_an_unrelated_barrel_indexed() {
        let mut w = barrel_world(2_000, false, true);
        // A symbol whose text cannot be split into segments.
        w.symbols
            .push(symbol("other::a:::b", SymbolKind::Function, "lib/x.ts"));
        let r = w.resolver();
        let asks = (0..2_000).map(|i| (module_of(i, false), format!("f{}", (i + 1) % 2_000)));
        let steps = steps(&r, asks);
        assert!(steps <= 10 * 2_000, "{steps} steps");
    }

    #[test]
    fn cycles_diamonds_and_chains_give_the_same_answers() {
        let mut w = World::default();
        // A package whose submodules glob it back, with more than a few.
        w.module("lib::pkg", &[]);
        for i in 0..9 {
            let sub = format!("lib::s{i}");
            w.module(&sub, &[&format!("n{i}"), "dup"]);
            w.glob("lib::pkg", &sub);
        }
        // Two of them lead back to it and to each other.
        w.glob("lib::s0", "lib::pkg");
        w.glob("lib::s1", "lib::s2");
        w.glob("lib::s2", "lib::s1");
        // A module that globs itself, and a glob that is listed twice.
        w.module("lib::selfish", &["me"]);
        w.glob("lib::selfish", "lib::selfish");
        w.glob("lib::selfish", "lib::pkg");
        w.glob("lib::selfish", "lib::pkg");
        assert!(assert_same_answers(&w, &["missing"]) > 20);
        assert_eq!(
            found(&w, "lib::selfish", "n4").as_deref(),
            Some("lib::s4::n4")
        );
        assert_eq!(
            found(&w, "lib::selfish", "dup").as_deref(),
            Some("lib::s0::dup")
        );
        let mut w = World::default();
        // A diamond.
        w.module("lib::top", &["t"]);
        w.module("lib::left", &["l"]);
        w.module("lib::right", &["r"]);
        w.module("lib::bottom", &["b"]);
        w.glob("lib::top", "lib::left");
        w.glob("lib::top", "lib::right");
        w.glob("lib::left", "lib::bottom");
        w.glob("lib::right", "lib::bottom");
        // A chain that is longer than the search goes.
        for i in 0..9 {
            w.module(&format!("lib::c{i}"), &[&format!("c{i}f")]);
            if i < 8 {
                w.glob(&format!("lib::c{i}"), &format!("lib::c{}", i + 1));
            }
        }
        // A glob of a name that is empty.
        w.glob("lib::top", "");
        assert!(assert_same_answers(&w, &["missing"]) > 20);
        assert_eq!(
            found(&w, "lib::top", "b").as_deref(),
            Some("lib::bottom::b")
        );
        assert_eq!(found(&w, "lib::c0", "c4f").as_deref(), Some("lib::c4::c4f"));
        assert_eq!(found(&w, "lib::c0", "c8f"), None);
    }

    /// What `lookup` of each of `names` in `module` answers with every glob
    /// target visited and with the index; the two must be equal.
    fn answers_in_both_modes(world: &World, module: &str, names: &[String]) -> Vec<Option<String>> {
        let r = world.resolver();
        names
            .iter()
            .map(|name| {
                r.all_globs.set(true);
                let all = r
                    .lookup(std::slice::from_ref(name), module, None)
                    .map(|s| s.qualified.clone());
                r.all_globs.set(false);
                let indexed = r
                    .lookup(std::slice::from_ref(name), module, None)
                    .map(|s| s.qualified.clone());
                assert_eq!(all, indexed, "{name} in {module}");
                all
            })
            .collect()
    }

    /// Modules `{prefix}0` to `{prefix}{count - 1}` that glob each other in a
    /// row, each with the name `{prefix}{i}n`.
    fn add_chain(w: &mut World, prefix: &str, count: usize) {
        for i in 0..count {
            w.module(&format!("lib::{prefix}{i}"), &[&format!("{prefix}{i}n")]);
            if i + 1 < count {
                w.glob(
                    &format!("lib::{prefix}{i}"),
                    &format!("lib::{prefix}{}", i + 1),
                );
            }
        }
    }

    fn chain_names(prefix: &str, count: usize) -> Vec<String> {
        (0..count).map(|i| format!("{prefix}{i}n")).collect()
    }

    #[test]
    fn a_chain_of_single_globs_resolves_to_depth_six_and_no_further() {
        let mut w = World::default();
        add_chain(&mut w, "m", 10);
        w.module("lib::app", &[]);
        w.glob("lib::app", "lib::m0");
        assert_same_answers(&w, &[]);
        let answers = answers_in_both_modes(&w, "lib::app", &chain_names("m", 10));
        // `m0` is searched at depth 0, and the search through `m6` at depth
        // 6 is the last that looks at a symbol: `m6n` resolves, `m7n` not.
        for (i, answer) in answers.iter().enumerate() {
            let wanted = (i <= MAX_REEXPORT_DEPTH).then(|| format!("lib::m{i}::m{i}n"));
            assert_eq!(*answer, wanted, "m{i}n");
        }
    }

    #[test]
    fn a_chain_entered_through_an_alias_gives_the_same_answers() {
        let mut w = World::default();
        add_chain(&mut w, "m", 10);
        w.module("lib::app", &[]);
        // The import hop counts in the same depth, so one glob fewer remains.
        for name in chain_names("m", 10) {
            w.import("lib::app", &name, &format!("lib::m0::{name}"));
        }
        w.module("lib::re", &[]);
        w.import("lib::re", "m0", "lib::m0");
        w.glob("lib::app2", "lib::re");
        w.module("lib::app2", &[]);
        assert_same_answers(&w, &[]);
        let answers = answers_in_both_modes(&w, "lib::app", &chain_names("m", 10));
        let reached: Vec<bool> = answers.iter().map(Option::is_some).collect();
        assert!(reached[0] && reached[MAX_REEXPORT_DEPTH - 1] && !reached[9]);
        // Through a re-export of a module and then the chain.
        let names = chain_names("m", 10);
        let paths: Vec<Vec<String>> = names
            .iter()
            .map(|n| vec!["m0".to_string(), n.clone()])
            .collect();
        let r = w.resolver();
        for p in &paths {
            r.all_globs.set(true);
            let all = r.lookup(p, "lib::app2", None).map(|s| s.qualified.clone());
            r.all_globs.set(false);
            let indexed = r.lookup(p, "lib::app2", None).map(|s| s.qualified.clone());
            assert_eq!(all, indexed, "{p:?}");
        }
    }

    #[test]
    fn a_diamond_on_a_chain_gives_the_same_answers_at_each_depth() {
        let mut w = World::default();
        add_chain(&mut w, "c", 9);
        w.module("lib::top", &["topn"]);
        w.module("lib::left", &["leftn"]);
        w.module("lib::right", &["rightn"]);
        w.glob("lib::top", "lib::left");
        w.glob("lib::top", "lib::right");
        w.glob("lib::left", "lib::c0");
        w.glob("lib::right", "lib::c0");
        w.module("lib::app", &[]);
        w.glob("lib::app", "lib::top");
        assert_same_answers(&w, &[]);
        let mut names = chain_names("c", 9);
        names.extend(["topn", "leftn", "rightn"].map(String::from));
        let answers = answers_in_both_modes(&w, "lib::app", &names);
        // The chain starts two globs below `top`: `c4n` is at depth 6.
        assert!(answers[4].is_some() && answers[5].is_none());
        assert!(answers[9].is_some() && answers[11].is_some());
    }

    #[test]
    fn a_cycle_in_the_middle_of_a_chain_gives_the_same_answers() {
        let mut w = World::default();
        add_chain(&mut w, "m", 10);
        w.glob("lib::m4", "lib::m3");
        w.module("lib::app", &[]);
        w.glob("lib::app", "lib::m0");
        assert_same_answers(&w, &[]);
        let answers = answers_in_both_modes(&w, "lib::app", &chain_names("m", 10));
        assert!(answers[6].is_some() && answers[7].is_none());
        // From inside the cycle too.
        answers_in_both_modes(&w, "lib::m3", &chain_names("m", 10));
        answers_in_both_modes(&w, "lib::m4", &chain_names("m", 10));
    }

    #[test]
    fn a_world_with_folder_barrels_gives_the_same_answers() {
        let w = barrel_world(150, true, true);
        assert!(assert_same_answers(&w, &[]) > 150);
    }

    fn methods(classes: usize) -> World {
        let mut w = World::default();
        for i in 0..classes {
            w.symbols.push(symbol(
                &format!("lib::c{i}::C{i}::update"),
                SymbolKind::Method,
                "lib/c.ts",
            ));
        }
        w
    }

    fn is_method(s: &Symbol) -> bool {
        s.kind == SymbolKind::Method
    }

    #[test]
    fn a_method_name_that_repeats_is_scanned_once() {
        let w = methods(BIG);
        let r = w.resolver();
        for _ in 0..BIG {
            let hit = r.by_bare_name(
                "update",
                "lib::caller",
                Language::TypeScript,
                is_method,
                false,
            );
            assert!(hit.is_none());
        }
        assert!(
            r.bare_scanned.get() <= 2 * BIG,
            "{} symbols scanned",
            r.bare_scanned.get()
        );
    }

    #[test]
    fn a_bare_name_gives_the_same_answer_cached_and_scanned() {
        let mut w = World::default();
        let files = [
            ("lib/a.ts", "lib::a::A"),
            ("lib/b.ts", "lib::b::B"),
            ("app/c.ts", "app::c::C"),
            ("lib/a.py", "lib::a::P"),
            ("lib/a.java", "lib::j::J"),
            ("lib/a.rs", "lib::r::R"),
            ("lib/a.go", "lib::g::G"),
        ];
        for (file, class) in files {
            for name in ["dup", "update"] {
                w.symbols.push(symbol(
                    &format!("{class}::{name}"),
                    SymbolKind::Method,
                    file,
                ));
            }
        }
        w.symbols
            .push(symbol("lib::a::A::solo", SymbolKind::Method, "lib/a.ts"));
        w.symbols
            .push(symbol("app::c::C::once", SymbolKind::Method, "app/c.ts"));
        let r = w.resolver();
        let languages = [
            Language::TypeScript,
            Language::JavaScript,
            Language::Python,
            Language::Java,
            Language::Go,
            Language::Rust,
            Language::Cpp,
        ];
        for language in languages {
            for module in ["lib::x", "lib::a", "app::y", "other::z"] {
                for name in ["dup", "update", "solo", "once", "none"] {
                    for private_here in [false, true] {
                        let scanned = r
                            .scan_bare_name(name, module, language, is_method, private_here)
                            .map(|(s, c)| (s.qualified.clone(), c));
                        for _ in 0..2 {
                            let cached = r
                                .by_bare_name(name, module, language, is_method, private_here)
                                .map(|(s, c)| (s.qualified.clone(), c));
                            assert_eq!(scanned, cached, "{name} in {module} for {language:?}");
                        }
                    }
                }
            }
        }
    }

    /// The edges of the repository's own `crates/` folder, resolved with the
    /// index and, from the same parsed files, without it (`scan_repo` checks
    /// that they are the same).
    #[test]
    #[ignore = "scans the crates of this repository; run with --ignored"]
    fn the_indexed_scan_of_this_repository_matches_the_full_one() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        crate::scan::COMPARE_WITH_FULL_GLOBS.with(|c| c.set(true));
        let facts = crate::scan::scan_repo(crates).unwrap();
        crate::scan::COMPARE_WITH_FULL_GLOBS.with(|c| c.set(false));
        assert!(facts.edges.len() > 1_000);
    }
}
