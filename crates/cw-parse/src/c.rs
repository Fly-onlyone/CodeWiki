//! C and C++ symbol and fact extraction, one walker for both languages.
//!
//! Written against the node kinds and field names published in the
//! grammars' own `node-types.json` (tree-sitter-c 0.24 and tree-sitter-cpp
//! 0.23). No query files are used.
//!
//! One walker serves both languages because the C++ grammar is the C one
//! plus more node kinds: every C construct has the same shape in both, and
//! the walk simply never meets the C++ kinds in a C file. The grammar is
//! chosen by `CInput::cpp`.
//!
//! # What a module is
//!
//! There are no packages. A module is the header/source pair of one name:
//! `src/net/socket.h` and `src/net/socket.c` (or `.cpp`) are the module
//! `net::socket`, the declaration in the header and the definition in the
//! source one symbol (the scan merges them; see `scan.rs`). A header with no
//! source, or a source with no header, is a module of its own. The scan
//! names the module and tells the parser, because pairing needs the other
//! files. Namespaces are not modules: a namespace spans many files, and in
//! most projects there is one. A symbol records the namespace it was
//! declared in as the attribute `namespace:a::b`, and a qualified name such
//! as `a::b::f()` is matched by the resolver against it.
//!
//! # Names
//!
//! A symbol is `<module>::<Name>`; a member is `<module>::<Class>::<name>`
//! and an enumerator `<module>::<Enum>::<NAME>`. An out-of-line definition
//! `void Foo::bar() {}` is a method of `Foo` in the module of the file that
//! defines it; the scan fixes the class chain once it knows the classes.
//!
//! # What is kept out
//!
//! Forward declarations of types (`struct Foo;`) name something another
//! header owns. A specialization is not a symbol: its body is walked for the
//! calls it makes, on behalf of the primary template. Include guards and
//! empty `#define`s are no symbols; an object-like macro with a value is a
//! constant and a function-like macro is a macro. Code under `#if` and
//! `#ifdef` is parsed in every branch, and a name declared in several is
//! kept once by the scan. Conditions are never evaluated.

use std::collections::HashSet;

use cw_core::{Error, Result, SymbolKind, Visibility};
use tree_sitter::{Node, Parser};

use crate::lang::{Sink, block_doc, collapse, field_all, named};
use crate::rust::ParsedFile;

#[cfg(test)]
thread_local! {
    /// Tests: the nodes listed to find the siblings of a preprocessor
    /// branch's children.
    static SIBLINGS_LISTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

mod declarations;
mod functions;
mod items;
mod references;
mod tests_found;
mod types;

/// What an `#include` names, as the scan decides it from the files of the
/// repository and what its build files declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Include {
    /// A header of the repository: the module that header belongs to.
    Repo(Vec<String>),
    /// A library the repository declares (CMake `find_package`, vcpkg,
    /// Conan): its name, and what the include takes from it.
    Library { package: String, name: String },
    /// The platform, or something the repository does not say anything about.
    Unknown,
}

/// What the scan tells the parser about one file.
pub struct CInput<'a> {
    /// The module the file belongs to (the header/source pair).
    pub module: &'a str,
    /// Parse with the C++ grammar.
    pub cpp: bool,
    /// Decides an `#include "x.h"` (`quoted`) or `#include <x.h>`.
    pub include: &'a dyn Fn(&str, bool) -> Include,
}

/// Attribute of a symbol that is only declared where it stands: a prototype,
/// an `extern` variable, an opaque typedef. The scan prefers the part that
/// defines it.
pub const DECLARATION_ATTR: &str = "declaration";
/// Attribute prefix: the namespace a symbol was declared in.
pub const NAMESPACE_ATTR: &str = "namespace:";
/// Attribute prefix, set by the parser and removed by the scan: the class an
/// out-of-line definition names before its name (`Foo` of `Foo::bar`).
pub const OUTLINE_ATTR: &str = "outline:";
/// Attribute prefix: the file that defines a symbol a header declares.
pub const IMPL_ATTR: &str = "impl:";
/// Attribute of a test: `test:<framework>`, with the test's own name in
/// `test-name:<name>` and the group it belongs to in `test-suite:<suite>`.
pub const TEST_ATTR: &str = "test";
pub const TEST_FRAMEWORK_ATTR: &str = "test-framework:";
pub const TEST_NAME_ATTR: &str = "test-name:";
pub const TEST_SUITE_ATTR: &str = "test-suite:";

/// Macros of the test frameworks that the grammar reads as a function
/// definition: `TEST(Suite, Name) { ... }`. The framework and whether the
/// first argument is a group (fixture, suite) or the name itself.
const FUNCTION_TESTS: [(&str, &str); 7] = [
    ("TEST", "gtest"),
    ("TEST_F", "gtest"),
    ("TEST_P", "gtest"),
    ("TYPED_TEST", "gtest"),
    ("TYPED_TEST_P", "gtest"),
    ("BOOST_AUTO_TEST_CASE", "boost"),
    ("BOOST_FIXTURE_TEST_CASE", "boost"),
];

/// Macros the grammar reads as a call followed by a block: `TEST_CASE("x")
/// { ... }`. They stand in the statement position, outside any function.
const BLOCK_TESTS: [&str; 3] = ["TEST_CASE", "SCENARIO", "TEST_CASE_METHOD"];

/// The entry points a program starts at.
pub const ENTRY_NAMES: [&str; 4] = ["main", "wmain", "WinMain", "wWinMain"];

/// Parse one C or C++ source file.
pub fn parse_c(file: &str, source: &str, input: &CInput) -> Result<ParsedFile> {
    let mut parser = Parser::new();
    let (language, label) = if input.cpp {
        (tree_sitter_cpp::LANGUAGE.into(), "C++")
    } else {
        (tree_sitter_c::LANGUAGE.into(), "C")
    };
    parser
        .set_language(&language)
        .map_err(|e| Error::external(format!("loading the {label} grammar"), e))?;
    // A macro that stands alone on its line (`FT_BEGIN_HEADER`,
    // `BSSL_NAMESPACE_BEGIN`) has no semicolon, and the grammar then reads
    // the declaration after it as part of it. Those lines are blanked in a
    // copy of the source, byte for byte, so that every position still stands.
    let blanked = blank_statement_macros(source);
    let source = blanked.as_deref().unwrap_or(source);
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| Error::invalid(format!("parser produced no tree for {file}")))?;
    let root = tree.root_node();
    let mut ex = Extractor {
        sink: Sink::new(file, source, input.module, root.has_error()),
        input,
    };
    let doc = file_doc(source);
    let name = file.rsplit('/').next().unwrap_or(file);
    ex.sink
        .module_symbol(name.to_string(), doc, 1, source.lines().count() as u32);
    let ctx = Ctx {
        scope: input.module.to_string(),
        class: None,
        namespace: Vec::new(),
        anonymous: false,
        access: Access::Public,
        in_class: false,
        generics: HashSet::new(),
    };
    ex.items(root, &ctx);
    Ok(ex.sink.out)
}

/// The source with the macros that the grammar cannot read set aside, byte
/// for byte, or `None` when there is none.
///
/// - A macro that stands alone on its line (`FT_BEGIN_HEADER`,
///   `BSSL_NAMESPACE_BEGIN`) has no semicolon, and the grammar then reads the
///   declaration after it as part of it: the line is blanked.
/// - A macro that wraps a return type (`FT_EXPORT( FT_Error ) name( ... )`)
///   is read as a statement followed by junk: its name and parentheses are
///   blanked, and the type stays.
///
/// Only a line that stands between declarations is touched: what comes
/// before it ends a statement, a block or a preprocessor line, and what
/// comes after it does not close or continue a list.
fn blank_statement_macros(source: &str) -> Option<String> {
    fn macro_name(line: &str) -> Option<&str> {
        let name_len = line
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
            .count();
        let name = &line[..name_len];
        // The whole word, not the capitals at the start of `FT_Int`.
        if line[name_len..].starts_with(|c: char| c.is_alphanumeric() || c == '_') {
            return None;
        }
        (name.len() >= 4 && name.contains('_') && !name.starts_with(|c: char| c.is_ascii_digit()))
            .then_some(name)
    }
    /// The text inside a pair of parentheses that opens `text` and closes
    /// before it ends, and what follows the closing one.
    fn arguments(text: &str) -> Option<(&str, &str)> {
        let inner_start = text.strip_prefix('(')?;
        let mut depth = 1i32;
        for (i, c) in inner_start.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((&inner_start[..i], &inner_start[i + 1..]));
                    }
                }
                '{' | '}' | ';' => return None,
                _ => {}
            }
        }
        None
    }
    fn is_comment(line: &str) -> bool {
        line.starts_with("//")
            || line.starts_with("/*")
            || line.starts_with('*')
            || line.ends_with("*/")
    }
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let mut edits: Vec<(usize, String)> = Vec::new();
    // The lines already blanked: for what comes after them, they are not there.
    let mut gone = vec![false; lines.len()];
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        let Some(name) = macro_name(line) else {
            continue;
        };
        let rest = line[name.len()..].trim_start();
        let before = lines[..i]
            .iter()
            .enumerate()
            .rev()
            .filter(|(at, _)| !gone[*at])
            .map(|(_, l)| l.trim())
            .find(|l| !l.is_empty() && !is_comment(l));
        let before_ok = before.is_none_or(|l| {
            l.starts_with('#') || l.ends_with(';') || l.ends_with('}') || l.ends_with('{')
        });
        let after = lines[i + 1..]
            .iter()
            .map(|l| l.trim())
            .find(|l| !l.is_empty() && !is_comment(l));
        if !before_ok {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        let width = raw.trim_end_matches(['\r', '\n']).len();
        // A lone macro. One with an argument list, whose next line is a name
        // followed at once by its parameters, wraps a type: `FT_LOCAL( int )`.
        let names_a_function = |l: &str| {
            let word = l
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .count();
            word > 0
                && !l.starts_with(|c: char| c.is_ascii_digit())
                && l[word..].trim_start().starts_with('(')
        };
        let alone = rest.is_empty()
            || (arguments(rest).is_some_and(|(_, tail)| tail.trim().is_empty())
                && !after.is_some_and(names_a_function));
        if alone {
            let continues = after.is_some_and(|l| {
                l.starts_with(['}', ')', ',', '.', '=', ']', '|', '&', '+', '-', '?', ':'])
            });
            if !continues {
                let mut blank = " ".repeat(width);
                blank.push_str(&raw[width..]);
                edits.push((i, blank));
                gone[i] = true;
            }
            continue;
        }
        // A macro around a return type, with the name of the function after
        // it on the line or the next.
        let Some((inner, tail)) = arguments(rest) else {
            continue;
        };
        if inner.contains(',') || inner.trim().is_empty() {
            continue;
        }
        let tail = tail.trim_start();
        let starts_name = |t: &str| t.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_');
        let next_is_name = if tail.is_empty() {
            after.is_some_and(starts_name)
        } else {
            starts_name(tail)
        };
        if !next_is_name {
            continue;
        }
        // `NAME` and its parentheses become spaces; the type stays.
        let open_at =
            indent + name.len() + (rest.as_ptr() as usize - line[name.len()..].as_ptr() as usize);
        let close_at = open_at + 1 + inner.len();
        let mut bytes = raw.as_bytes().to_vec();
        for byte in bytes.iter_mut().take(open_at + 1).skip(indent) {
            *byte = b' ';
        }
        bytes[close_at] = b' ';
        if let Ok(text) = String::from_utf8(bytes) {
            edits.push((i, text));
        }
    }
    if edits.is_empty() {
        return None;
    }
    let mut text = String::with_capacity(source.len());
    let mut next = edits.iter().peekable();
    for (i, line) in lines.iter().enumerate() {
        match next.peek() {
            Some((at, replaced)) if *at == i => {
                text.push_str(replaced);
                next.next();
            }
            _ => text.push_str(line),
        }
    }
    Some(text)
}

/// A leading `//!` block or a `/*! */` or `/** @file */` comment: the
/// documentation of the file. Other comments at the top are mostly licenses,
/// and a `/** */` comment is the documentation of the declaration below it.
fn file_doc(source: &str) -> String {
    let head = source.trim_start_matches('\u{feff}').trim_start();
    if head.starts_with("//!") {
        return head
            .lines()
            .take_while(|l| l.trim_start().starts_with("//!"))
            .map(|l| {
                let l = l.trim_start()[3..].to_string();
                l.strip_prefix(' ').map(str::to_string).unwrap_or(l)
            })
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();
    }
    if let Some(rest) = head
        .strip_prefix("/*!")
        .or_else(|| head.strip_prefix("/**"))
        && let Some(end) = rest.find("*/")
    {
        let text = &rest[..end];
        let wanted = head.starts_with("/*!") || text.contains("@file") || text.contains("\\file");
        if wanted {
            return clean_block(text);
        }
    }
    String::new()
}

fn clean_block(inner: &str) -> String {
    inner
        .lines()
        .map(|l| {
            let l = l.trim();
            let l = l.strip_prefix('*').unwrap_or(l);
            l.strip_prefix(' ').unwrap_or(l).trim_end()
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Public,
    Protected,
    Private,
}

#[derive(Clone)]
struct Ctx {
    /// Qualified name new symbols nest under: the module or the class.
    scope: String,
    /// Qualified name of the enclosing class, for `this->`.
    class: Option<String>,
    namespace: Vec<String>,
    /// Inside an anonymous namespace: private to the file.
    anonymous: bool,
    /// Access of the members now being read.
    access: Access,
    in_class: bool,
    /// Names of template parameters in reach: not types of the repository.
    generics: HashSet<String>,
}

struct Extractor<'a, 'i> {
    sink: Sink<'a>,
    input: &'i CInput<'i>,
}

/// What a declarator names.
struct Declared<'t> {
    name: String,
    /// Scope written before the name: `Foo` and `ns` of `ns::Foo::bar`.
    qualifier: Vec<String>,
    /// The `function_declarator`, when the name is a function's.
    function: Option<Node<'t>>,
    /// `f<int>` or `Foo<T*>`: the name of a specialization.
    specialization: bool,
    /// A destructor, a constructor-like name, a conversion or an operator.
    special: bool,
    _node: std::marker::PhantomData<Node<'t>>,
}

fn is_macro_name(name: &str) -> bool {
    name.len() >= 2
        && name.chars().any(|c| c.is_ascii_uppercase())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// A name that by convention is a constant: `MAX_SIZE`, `kDefault`.
fn is_constant_name(name: &str) -> bool {
    is_macro_name(name)
        || (name.len() > 1
            && name.starts_with('k')
            && name[1..].chars().next().is_some_and(char::is_uppercase))
}

impl<'a> Extractor<'a, '_> {
    fn text(&self, node: Node) -> &'a str {
        self.sink.text(node)
    }

    // ----- comments -----

    /// The comment lines directly above `node`, markers stripped. Plain `//`
    /// and `/* */` comments count: C code seldom has any other kind.
    fn doc(&self, node: Node) -> String {
        let mut parts: Vec<String> = Vec::new();
        let mut next_row = node.start_position().row;
        let mut current = node.prev_sibling();
        while let Some(prev) = current {
            if prev.kind() != "comment" || prev.end_position().row + 1 < next_row {
                break;
            }
            // A comment on the line of the previous declaration belongs to it.
            if let Some(before) = prev.prev_sibling()
                && before.kind() != "comment"
                && before.end_position().row == prev.start_position().row
            {
                break;
            }
            parts.push(comment_text(self.text(prev)));
            next_row = prev.start_position().row;
            current = prev.prev_sibling();
        }
        parts.reverse();
        let text = parts.join("\n").trim().to_string();
        let lower = text.to_ascii_lowercase();
        // A line of dashes, a license, a banner: not a description.
        if !text.chars().any(char::is_alphanumeric)
            || lower.contains("copyright")
            || lower.contains("license")
            || lower.contains("spdx-")
        {
            return String::new();
        }
        text
    }

    // ----- includes -----

    fn include(&mut self, node: Node) {
        let Some(path) = node.child_by_field_name("path") else {
            return;
        };
        let (spec, quoted) = match path.kind() {
            "string_literal" => (self.text(path).trim_matches('"').to_string(), true),
            "system_lib_string" => (
                self.text(path)
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_string(),
                false,
            ),
            _ => return,
        };
        match (self.input.include)(&spec, quoted) {
            Include::Repo(module) => self.sink.import(module, "", true, false),
            Include::Library { package, name } => self.sink.import_external(&package, &name),
            Include::Unknown => {}
        }
    }

    // ----- macros -----

    fn define(&mut self, node: Node, ctx: &Ctx) {
        let Some(name_node) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name_node);
        let function = node.kind() == "preproc_function_def";
        let value = node
            .child_by_field_name("value")
            .map(|v| collapse(&self.text(v).replace("\\\r\n", " ").replace("\\\n", " ")))
            .unwrap_or_default();
        // An include guard or a flag: `#define FOO_H`, `#define HAVE_X`.
        if !function && (value.is_empty() || value == name) {
            return;
        }
        let params = node
            .child_by_field_name("parameters")
            .map(|p| self.text(p))
            .unwrap_or("");
        let signature = collapse(&format!("#define {name}{params} {value}"));
        let doc = self.doc(node);
        let kind = if function {
            SymbolKind::Macro
        } else {
            SymbolKind::Const
        };
        let symbol = self.sink.symbol(&ctx.scope, name, kind, node);
        symbol.signature = signature;
        symbol.doc = doc;
        symbol.attrs.push("macro".to_string());
        if !ctx.namespace.is_empty() {
            symbol.attrs.push(namespace_attr(&ctx.namespace));
        }
        let qualified = symbol.qualified.clone();
        // A macro's value mentions names too: `#define SIZE (sizeof(struct foo))`.
        if let Some(value) = node.child_by_field_name("value") {
            self.names_in_text(self.text(value), &qualified);
        }
    }

    /// The upper-case names in a macro's text: constants and other macros.
    fn names_in_text(&mut self, text: &str, owner: &str) {
        let mut word = String::new();
        let mut words: Vec<String> = Vec::new();
        for c in text.chars().chain(std::iter::once(' ')) {
            if c.is_alphanumeric() || c == '_' {
                word.push(c);
            } else if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
        }
        for word in words {
            if is_macro_name(&word) {
                self.sink.value(owner, vec![word]);
            }
        }
    }

    // ----- declarators -----

    fn declared<'t>(&self, node: Node<'t>) -> Option<Declared<'t>> {
        match node.kind() {
            "function_declarator" => {
                let inner = node.child_by_field_name("declarator")?;
                let mut declared = self.declared(inner)?;
                // `int (*callback)(int)` is a variable of function-pointer
                // type; `int (*get(void))(int)` is a function returning one.
                if inner.kind() != "parenthesized_declarator" && declared.function.is_none() {
                    declared.function = Some(node);
                }
                Some(declared)
            }
            "pointer_declarator"
            | "reference_declarator"
            | "array_declarator"
            | "parenthesized_declarator"
            | "attributed_declarator"
            | "init_declarator"
            | "abstract_function_declarator" => {
                if let Some(inner) = node.child_by_field_name("declarator") {
                    return self.declared(inner);
                }
                named(node).into_iter().find_map(|c| self.declared(c))
            }
            "identifier" | "field_identifier" | "type_identifier" | "namespace_identifier" => {
                Some(Declared {
                    name: self.text(node).to_string(),
                    qualifier: Vec::new(),
                    function: None,
                    specialization: false,
                    special: false,
                    _node: std::marker::PhantomData,
                })
            }
            "destructor_name" => Some(Declared {
                name: format!("~{}", collapse(&self.text(node)[1..])),
                qualifier: Vec::new(),
                function: None,
                specialization: false,
                special: true,
                _node: std::marker::PhantomData,
            }),
            "operator_name" | "operator_cast" => Some(Declared {
                name: collapse(self.text(node)),
                qualifier: Vec::new(),
                function: None,
                specialization: false,
                special: true,
                _node: std::marker::PhantomData,
            }),
            "template_function" | "template_method" | "template_type" => {
                let mut declared = self.declared(node.child_by_field_name("name")?)?;
                declared.specialization = true;
                Some(declared)
            }
            "qualified_identifier" => {
                let mut qualifier = Vec::new();
                if let Some(scope) = node.child_by_field_name("scope") {
                    qualifier.extend(self.scope_names(scope));
                }
                let mut declared = self.declared(node.child_by_field_name("name")?)?;
                qualifier.append(&mut declared.qualifier);
                declared.qualifier = qualifier;
                // `Foo<T>::bar` names a member of the primary template.
                Some(declared)
            }
            _ => None,
        }
    }

    fn scope_names(&self, scope: Node) -> Vec<String> {
        match scope.kind() {
            "template_type" => scope
                .child_by_field_name("name")
                .map(|n| vec![self.text(n).to_string()])
                .unwrap_or_default(),
            "namespace_identifier" | "type_identifier" | "identifier" => {
                vec![self.text(scope).to_string()]
            }
            _ => Vec::new(),
        }
    }

    // ----- visibility, signatures -----

    fn is_static(&self, node: Node) -> bool {
        named(node)
            .into_iter()
            .any(|c| c.kind() == "storage_class_specifier" && self.text(c) == "static")
    }

    fn has_qualifier(&self, node: Node, word: &str) -> bool {
        named(node).into_iter().any(|c| {
            matches!(c.kind(), "type_qualifier" | "storage_class_specifier") && self.text(c) == word
        })
    }

    fn visibility(&self, node: Node, ctx: &Ctx) -> Visibility {
        if ctx.in_class {
            return match ctx.access {
                Access::Public => Visibility::Public,
                Access::Protected => Visibility::Crate,
                Access::Private => Visibility::Private,
            };
        }
        if ctx.anonymous || self.is_static(node) {
            Visibility::Private
        } else {
            Visibility::Public
        }
    }

    fn finish(&self, symbol: &mut cw_core::Symbol, ctx: &Ctx, template: Option<&Template>) {
        if !ctx.namespace.is_empty() {
            symbol.attrs.push(namespace_attr(&ctx.namespace));
        }
        if template.is_some() {
            symbol.attrs.push("template".to_string());
        }
    }
}

struct Template<'t> {
    node: Node<'t>,
    #[allow(dead_code)]
    specialization: bool,
}

fn namespace_attr(namespace: &[String]) -> String {
    format!("{NAMESPACE_ATTR}{}", namespace.join("::"))
}

/// `Foo`, `_Foo`, `foo_t`, `FOO` and `foo` are one name for the purpose of
/// `typedef struct _foo { ... } foo_t;`.
pub(crate) fn same_type_name(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        s.trim_matches('_')
            .trim_end_matches("_t")
            .trim_end_matches("_s")
            .trim_end_matches("_st")
            .replace('_', "")
            .to_ascii_lowercase()
    };
    !a.is_empty() && norm(a) == norm(b)
}

/// A test's name made usable as a name segment.
fn sanitize_test_name(name: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in name.chars() {
        if c.is_alphanumeric() || c == '_' {
            if gap && !out.is_empty() {
                out.push('_');
            }
            gap = false;
            out.push(c);
        } else {
            gap = true;
        }
    }
    out
}

/// A comment's text without its markers.
fn comment_text(raw: &str) -> String {
    if let Some(doc) = block_doc(raw) {
        return doc;
    }
    if let Some(rest) = raw.strip_prefix("/*") {
        let inner = rest.strip_suffix("*/").unwrap_or(rest);
        let inner = inner.strip_prefix('!').unwrap_or(inner);
        return clean_block(inner);
    }
    let rest = raw
        .strip_prefix("///")
        .or_else(|| raw.strip_prefix("//!"))
        .or_else(|| raw.strip_prefix("//"))
        .unwrap_or(raw);
    rest.strip_prefix(' ')
        .unwrap_or(rest)
        .trim_end()
        .to_string()
}

#[cfg(test)]
mod tests;
