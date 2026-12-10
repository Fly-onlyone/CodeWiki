//! How the walk reads type specifiers: structs, classes, enums, unions and aliases.

use super::*;

impl<'a> Extractor<'a, '_> {
    pub(super) fn type_spec(
        &mut self,
        node: Node,
        outer: Node,
        ctx: &Ctx,
        template: Option<&Template>,
    ) {
        let signature = String::new();
        self.type_spec_named(node, outer, ctx, template, None, signature);
    }

    /// A struct, union, class or enum with a body. `name` replaces the tag
    /// when a typedef gives the type its name.
    pub(super) fn type_spec_named(
        &mut self,
        node: Node,
        outer: Node,
        ctx: &Ctx,
        template: Option<&Template>,
        name: Option<&str>,
        typedef_signature: String,
    ) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let tag_node = node.child_by_field_name("name");
        let is_enum = node.kind() == "enum_specifier";
        let specialization = tag_node.is_some_and(|t| t.kind() == "template_type");
        let written: Option<String> = match (name, tag_node) {
            (Some(name), _) => Some(name.to_string()),
            (None, Some(tag)) => Some(match tag.kind() {
                "template_type" => tag
                    .child_by_field_name("name")
                    .map(|n| self.text(n).to_string())
                    .unwrap_or_default(),
                "qualified_identifier" => self.declared(tag).map(|d| d.name).unwrap_or_default(),
                _ => self.text(tag).to_string(),
            }),
            (None, None) => None,
        };
        // `struct Outer::Inner { ... }` defines a nested type out of line.
        let qualifier = tag_node
            .filter(|t| t.kind() == "qualified_identifier")
            .and_then(|t| self.declared(t))
            .map(|d| d.qualifier)
            .unwrap_or_default();
        let Some(written) = written.filter(|w| !w.is_empty()) else {
            // An anonymous type: its members belong to whatever holds it.
            if is_enum {
                self.enumerators(body, &ctx.scope, ctx);
            } else {
                self.members(body, &ctx.scope, ctx, node, &ctx.scope.clone());
            }
            return;
        };
        let keyword = self.keyword_of(node);
        let kind = match keyword {
            "class" if is_enum => SymbolKind::Enum,
            _ if is_enum => SymbolKind::Enum,
            "union" => SymbolKind::Union,
            "class" => SymbolKind::Class,
            _ => SymbolKind::Struct,
        };
        let is_class_keyword = keyword == "class" && !is_enum;
        let end = body.start_byte();
        let signature = if typedef_signature.is_empty() {
            self.signature(outer, end)
        } else {
            typedef_signature
        };
        let doc = self.doc(outer);
        let scope = match qualifier.last() {
            Some(outer_class) => format!("{}::{outer_class}", ctx.scope),
            None => ctx.scope.clone(),
        };
        if specialization {
            // Not a symbol; read it for the calls it makes.
            let owner = format!("{scope}::{written}");
            if !is_enum {
                let mut inner = ctx.clone();
                inner.class = Some(owner.clone());
                inner.in_class = true;
                self.members(body, &owner, &inner, node, &owner);
            }
            return;
        }
        let mut visibility = if ctx.in_class {
            match ctx.access {
                Access::Public => Visibility::Public,
                Access::Protected => Visibility::Crate,
                Access::Private => Visibility::Private,
            }
        } else if ctx.anonymous {
            Visibility::Private
        } else {
            Visibility::Public
        };
        if matches!(kind, SymbolKind::Class | SymbolKind::Struct) && ctx.in_class {
            // A nested type keeps its own access.
        } else if self.is_static_parent(outer) {
            visibility = Visibility::Private;
        }
        let (pure, concrete) = if is_enum {
            (0, 0)
        } else {
            self.interface_shape(body)
        };
        let interface = !is_enum && pure > 0 && concrete == 0;
        let mut attrs = vec![];
        if !is_enum && pure > 0 && !interface {
            attrs.push("abstract".to_string());
        }
        if !qualifier.is_empty() {
            attrs.push(format!("{OUTLINE_ATTR}{}", qualifier.join("::")));
        }
        let symbol_kind = if interface {
            SymbolKind::Interface
        } else {
            kind
        };
        let symbol = self.sink.symbol(&scope, &written, symbol_kind, node);
        symbol.visibility = visibility;
        symbol.signature = signature;
        symbol.doc = doc;
        symbol.attrs = attrs;
        if let Some(template) = template {
            symbol.start_line = template.node.start_position().row as u32 + 1;
        }
        let mut copy = symbol.clone();
        self.finish(&mut copy, ctx, template);
        let last = self.sink.out.symbols.len() - 1;
        self.sink.out.symbols[last] = copy;
        let qualified = format!("{scope}::{written}");
        for child in named(node) {
            if child.kind() == "base_class_clause" {
                self.bases(child, &qualified, ctx);
            }
        }
        if is_enum {
            if let Some(base) = node.child_by_field_name("base") {
                self.walk(base, &qualified, ctx);
            }
            self.enumerators(body, &qualified, ctx);
            return;
        }
        let mut inner = ctx.clone();
        inner.in_class = true;
        inner.class = Some(qualified.clone());
        inner.access = if is_class_keyword {
            Access::Private
        } else {
            Access::Public
        };
        self.members(body, &qualified, &inner, node, &qualified);
    }

    pub(super) fn is_static_parent(&self, outer: Node) -> bool {
        outer.kind() == "declaration" && self.is_static(outer)
    }

    /// Pure virtual members, and the members that keep a class from being a
    /// pure interface: data, and functions with a body or no `virtual`.
    pub(super) fn interface_shape(&self, body: Node) -> (usize, usize) {
        let mut pure = 0;
        let mut concrete = 0;
        let mut stack = named(body);
        while let Some(member) = stack.pop() {
            match member.kind() {
                "preproc_if" | "preproc_ifdef" | "preproc_else" | "preproc_elif" => {
                    stack.extend(named(member));
                }
                "field_declaration" | "declaration" => {
                    let declarators = field_all(member, "declarator");
                    for declarator in declarators {
                        let Some(declared) = self.declared(declarator) else {
                            continue;
                        };
                        if declared.function.is_none() {
                            if !self.is_static(member) {
                                concrete += 1;
                            }
                            continue;
                        }
                        let is_pure = member
                            .child_by_field_name("default_value")
                            .is_some_and(|v| self.text(v) == "0");
                        if is_pure {
                            pure += 1;
                        } else if (!declared.special || declared.name.starts_with("operator"))
                            && !self.is_static(member)
                        {
                            concrete += 1;
                        }
                    }
                }
                "function_definition" => {
                    let special = member
                        .child_by_field_name("declarator")
                        .and_then(|d| self.declared(d))
                        .is_some_and(|d| d.special && d.name.starts_with('~'));
                    let defaulted = named(member)
                        .iter()
                        .any(|c| c.kind() == "default_method_clause");
                    if !special && !defaulted && !self.is_static(member) {
                        concrete += 1;
                    }
                }
                "template_declaration" => concrete += 1,
                _ => {}
            }
        }
        (pure, concrete)
    }

    pub(super) fn bases(&mut self, clause: Node, class: &str, ctx: &Ctx) {
        for base in named(clause) {
            match base.kind() {
                "type_identifier" | "qualified_identifier" | "template_type" => {
                    let path = self.type_path(base);
                    if !path.is_empty() {
                        self.sink.inherits(class, path);
                    }
                }
                _ => {}
            }
        }
        let _ = ctx;
    }

    pub(super) fn enumerators(&mut self, body: Node, scope: &str, ctx: &Ctx) {
        for child in named(body) {
            match child.kind() {
                "enumerator" => {
                    let Some(name) = child.child_by_field_name("name") else {
                        continue;
                    };
                    let name = self.text(name).to_string();
                    let doc = self.doc(child);
                    let visibility = if ctx.anonymous {
                        Visibility::Private
                    } else {
                        Visibility::Public
                    };
                    let symbol = self.sink.symbol(scope, &name, SymbolKind::Const, child);
                    symbol.signature = name.clone();
                    symbol.doc = doc;
                    symbol.visibility = visibility;
                    let owner = symbol.qualified.clone();
                    let mut copy = symbol.clone();
                    self.finish(&mut copy, ctx, None);
                    let last = self.sink.out.symbols.len() - 1;
                    self.sink.out.symbols[last] = copy;
                    if let Some(value) = child.child_by_field_name("value") {
                        self.walk(value, &owner, ctx);
                    }
                }
                "preproc_if" | "preproc_ifdef" | "preproc_else" | "preproc_elif" => {
                    self.enumerators(child, scope, ctx);
                }
                _ => {}
            }
        }
    }

    /// The members of a class body.
    pub(super) fn members(&mut self, body: Node, scope: &str, ctx: &Ctx, class: Node, owner: &str) {
        let _ = class;
        let mut inner = ctx.clone();
        inner.scope = scope.to_string();
        for member in named(body) {
            self.member(member, owner, &mut inner);
        }
    }

    pub(super) fn member(&mut self, member: Node, owner: &str, ctx: &mut Ctx) {
        match member.kind() {
            "access_specifier" => {
                ctx.access = match self.text(member) {
                    "private" => Access::Private,
                    "protected" => Access::Protected,
                    _ => Access::Public,
                };
            }
            "function_definition" => self.function(member, member, ctx),
            "field_declaration" | "declaration" => self.field(member, owner, ctx),
            "template_declaration" => self.template(member, ctx),
            "alias_declaration" => self.alias(member, member, ctx),
            "type_definition" => self.typedef(member, ctx),
            "class_specifier" | "struct_specifier" | "union_specifier" | "enum_specifier" => {
                self.type_spec(member, member, ctx, None);
            }
            "friend_declaration" => {
                // A friend function's body still makes calls.
                for child in named(member) {
                    if child.kind() == "function_definition"
                        && let Some(body) = child.child_by_field_name("body")
                    {
                        self.walk(body, owner, ctx);
                    }
                }
            }
            "preproc_def" | "preproc_function_def" => self.define(member, ctx),
            "preproc_if" | "preproc_ifdef" | "preproc_else" | "preproc_elif" => {
                let condition = member.child_by_field_name("condition").map(|c| c.id());
                for child in named(member) {
                    if Some(child.id()) != condition {
                        self.member(child, owner, ctx);
                    }
                }
            }
            "preproc_include" => self.include(member),
            "ERROR" => {
                for child in named(member) {
                    self.member(child, owner, ctx);
                }
            }
            _ => {}
        }
    }

    /// A data member, a member function declaration or a static member.
    pub(super) fn field(&mut self, node: Node, owner: &str, ctx: &Ctx) {
        let static_member = self.is_static(node);
        let constant = self.has_qualifier(node, "const") || self.has_qualifier(node, "constexpr");
        let type_node = node.child_by_field_name("type");
        if let Some(ty) = type_node
            && matches!(
                ty.kind(),
                "class_specifier" | "struct_specifier" | "union_specifier" | "enum_specifier"
            )
        {
            self.type_spec(ty, node, ctx, None);
        } else if let Some(ty) = type_node {
            self.walk(ty, owner, ctx);
        }
        for declarator in field_all(node, "declarator") {
            let Some(declared) = self.declared(declarator) else {
                continue;
            };
            if let Some(function) = declared.function {
                let signature = self.signature(node, node.end_byte());
                let doc = self.doc(node);
                self.callable(node, &declared, function, signature, doc, true, ctx, None);
                let me = format!("{}::{}", ctx.scope, declared.name);
                if let Some(parameters) = function.child_by_field_name("parameters") {
                    self.walk(parameters, &me, ctx);
                }
                continue;
            }
            if declarator.kind() == "init_declarator" || static_member {
                // `static const int N = 3;`
            }
            if static_member {
                let kind = if constant {
                    SymbolKind::Const
                } else {
                    SymbolKind::Static
                };
                let signature = self.signature(node, node.end_byte());
                let doc = self.doc(node);
                let visibility = self.visibility(node, ctx);
                let symbol = self.sink.symbol(&ctx.scope, &declared.name, kind, node);
                symbol.signature = signature;
                symbol.doc = doc;
                symbol.visibility = visibility;
                symbol.attrs.push(DECLARATION_ATTR.to_string());
            }
        }
        // The values of data members mention names too.
        for value in field_all(node, "default_value") {
            self.walk(value, owner, ctx);
        }
    }
}
