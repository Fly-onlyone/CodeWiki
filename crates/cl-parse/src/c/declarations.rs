//! How the walk reads declarations: variables, typedefs, prototypes and members.

use super::*;

impl<'a> Extractor<'a, '_> {
    pub(super) fn declaration(&mut self, node: Node, outer: Node, ctx: &Ctx) {
        self.declaration_in(node, outer, ctx, None);
    }

    /// A declaration: prototypes, variables, constants, and the types they
    /// declare along the way.
    pub(super) fn declaration_in(
        &mut self,
        node: Node,
        outer: Node,
        ctx: &Ctx,
        template: Option<&Template>,
    ) {
        let type_node = node.child_by_field_name("type");
        let constant = self.has_qualifier(node, "const") || self.has_qualifier(node, "constexpr");
        let declarators = field_all(node, "declarator");
        // `struct Foo { ... } foo;` declares the type as well.
        if let Some(ty) = type_node
            && matches!(
                ty.kind(),
                "class_specifier" | "struct_specifier" | "union_specifier" | "enum_specifier"
            )
        {
            self.type_spec(ty, outer, ctx, template);
        } else if let Some(ty) = type_node {
            self.walk(ty, &ctx.scope, ctx);
        }
        let mut any = false;
        for declarator in declarators {
            let Some(declared) = self.declared(declarator) else {
                continue;
            };
            any = true;
            if let Some(function) = declared.function {
                let signature = self.signature(outer, node.end_byte());
                let doc = self.doc(outer);
                self.callable(
                    node, &declared, function, signature, doc, true, ctx, template,
                );
                let owner = self.owner_of(&declared, ctx);
                // Types in the parameters and the return type.
                if let Some(parameters) = function.child_by_field_name("parameters") {
                    self.walk(parameters, &owner, ctx);
                }
                if let Some(ty) = type_node {
                    self.walk(ty, &owner, ctx);
                }
                continue;
            }
            if declared.specialization || !declared.qualifier.is_empty() && !ctx.in_class {
                // A static member defined outside its class: `int Foo::n = 1;`.
                if let Some(class) = declared.qualifier.last()
                    && !declared.specialization
                {
                    let scope = format!("{}::{class}", ctx.scope);
                    let kind = if constant {
                        SymbolKind::Const
                    } else {
                        SymbolKind::Static
                    };
                    let signature = self.signature(outer, node.end_byte());
                    let symbol = self.sink.symbol(&scope, &declared.name, kind, node);
                    symbol.signature = signature;
                    symbol.attrs.push(format!("{OUTLINE_ATTR}{class}"));
                }
                continue;
            }
            let kind = if constant {
                SymbolKind::Const
            } else {
                SymbolKind::Static
            };
            let extern_only =
                self.has_qualifier(node, "extern") && declarator.kind() != "init_declarator";
            let signature = self.signature(outer, node.end_byte());
            let doc = self.doc(outer);
            let visibility = self.visibility(node, ctx);
            let symbol = self.sink.symbol(&ctx.scope, &declared.name, kind, node);
            symbol.visibility = visibility;
            symbol.signature = signature;
            symbol.doc = doc;
            if extern_only {
                symbol.attrs.push(DECLARATION_ATTR.to_string());
            }
            let owner = symbol.qualified.clone();
            let mut copy = symbol.clone();
            self.finish(&mut copy, ctx, template);
            let last = self.sink.out.symbols.len() - 1;
            self.sink.out.symbols[last] = copy;
            if let Some(ty) = type_node {
                self.walk(ty, &owner, ctx);
            }
            if declarator.kind() == "init_declarator"
                && let Some(value) = declarator.child_by_field_name("value")
            {
                self.walk(value, &owner, ctx);
            }
        }
        if !any && type_node.is_none() {
            // Nothing declared that we know; read it for what it mentions.
            self.walk(node, &ctx.scope, ctx);
        }
    }

    /// `typedef <type> name;`.
    pub(super) fn typedef(&mut self, node: Node, ctx: &Ctx) {
        let Some(ty) = node.child_by_field_name("type") else {
            return;
        };
        let names: Vec<(String, Node)> = field_all(node, "declarator")
            .into_iter()
            .filter_map(|d| self.declared(d).map(|x| (x.name, d)))
            .collect();
        let is_spec = matches!(
            ty.kind(),
            "class_specifier" | "struct_specifier" | "union_specifier" | "enum_specifier"
        );
        let has_body = is_spec && ty.child_by_field_name("body").is_some();
        let tag = if is_spec {
            ty.child_by_field_name("name")
                .map(|n| self.text(n).to_string())
        } else {
            None
        };
        let mut done_type = false;
        if has_body {
            // `typedef struct { ... } Name;` is the struct `Name`.
            // `typedef struct tag { ... } Name;` is the struct `tag` and an
            // alias, unless the two names are one in all but spelling.
            let same = tag
                .as_deref()
                .zip(names.first())
                .is_some_and(|(tag, (name, _))| same_type_name(tag, name));
            if tag.is_none() || same {
                if let Some((name, _)) = names.first() {
                    let signature = match &tag {
                        Some(tag) => {
                            format!("typedef {} {tag} {{ ... }} {name}", self.keyword_of(ty))
                        }
                        None => format!("typedef {} {{ ... }} {name}", self.keyword_of(ty)),
                    };
                    self.type_spec_named(ty, node, ctx, None, Some(name), signature);
                    done_type = true;
                }
            } else {
                self.type_spec(ty, node, ctx, None);
                done_type = true;
            }
        }
        for (name, declarator) in names {
            if done_type && tag.is_none() {
                continue;
            }
            if done_type && same_type_name(tag.as_deref().unwrap_or(""), &name) {
                continue;
            }
            let signature = collapse(self.text(node));
            let doc = self.doc(node);
            let visibility = if ctx.anonymous {
                Visibility::Private
            } else {
                Visibility::Public
            };
            let symbol = self
                .sink
                .symbol(&ctx.scope, &name, SymbolKind::TypeAlias, node);
            symbol.signature = signature;
            symbol.doc = doc;
            symbol.visibility = visibility;
            if !has_body && is_spec {
                symbol.attrs.push(DECLARATION_ATTR.to_string());
            }
            let owner = symbol.qualified.clone();
            let mut copy = symbol.clone();
            self.finish(&mut copy, ctx, None);
            let last = self.sink.out.symbols.len() - 1;
            self.sink.out.symbols[last] = copy;
            if !has_body {
                self.walk(ty, &owner, ctx);
            }
            if let Some(function) = self.declared(declarator).and_then(|d| d.function)
                && let Some(parameters) = function.child_by_field_name("parameters")
            {
                self.walk(parameters, &owner, ctx);
            }
        }
    }

    pub(super) fn keyword_of(&self, spec: Node) -> &'static str {
        match spec.kind() {
            "class_specifier" => "class",
            "union_specifier" => "union",
            "enum_specifier" => "enum",
            _ => "struct",
        }
    }

    /// `using Name = type;`
    pub(super) fn alias(&mut self, node: Node, outer: Node, ctx: &Ctx) {
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let name = self.text(name).to_string();
        let signature = self.signature(outer, node.end_byte());
        let doc = self.doc(outer);
        let visibility = self.visibility(node, ctx);
        let symbol = self
            .sink
            .symbol(&ctx.scope, &name, SymbolKind::TypeAlias, node);
        symbol.signature = signature;
        symbol.doc = doc;
        symbol.visibility = visibility;
        let owner = symbol.qualified.clone();
        let mut copy = symbol.clone();
        self.finish(&mut copy, ctx, None);
        let last = self.sink.out.symbols.len() - 1;
        self.sink.out.symbols[last] = copy;
        if let Some(ty) = node.child_by_field_name("type") {
            self.walk(ty, &owner, ctx);
        }
    }
}
