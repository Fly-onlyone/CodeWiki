//! How the walk reads the references of a body: calls, types and values it names.

use super::*;

impl<'a> Extractor<'a, '_> {
    /// Path of a type with its template arguments removed.
    pub(super) fn type_path(&self, node: Node) -> Vec<String> {
        match node.kind() {
            "type_identifier" | "namespace_identifier" | "identifier" => {
                vec![self.text(node).to_string()]
            }
            "qualified_identifier" => {
                let mut path = node
                    .child_by_field_name("scope")
                    .map(|s| self.type_path(s))
                    .unwrap_or_default();
                if let Some(name) = node.child_by_field_name("name") {
                    path.extend(self.type_path(name));
                }
                path
            }
            "template_type" | "template_function" => node
                .child_by_field_name("name")
                .map(|n| self.type_path(n))
                .unwrap_or_default(),
            "struct_specifier" | "class_specifier" | "union_specifier" | "enum_specifier" => node
                .child_by_field_name("name")
                .filter(|_| node.child_by_field_name("body").is_none())
                .map(|n| self.type_path(n))
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// A call's callee as a path, when it is a name.
    pub(super) fn callee_path(&self, node: Node) -> Vec<String> {
        match node.kind() {
            "identifier" | "namespace_identifier" => vec![self.text(node).to_string()],
            "qualified_identifier" => {
                let mut path = node
                    .child_by_field_name("scope")
                    .map(|s| self.type_path(s))
                    .unwrap_or_default();
                if let Some(name) = node.child_by_field_name("name") {
                    path.extend(self.callee_path(name));
                }
                path
            }
            "template_function" | "template_method" => node
                .child_by_field_name("name")
                .map(|n| self.callee_path(n))
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    pub(super) fn walk_children(&mut self, node: Node, owner: &str, ctx: &Ctx) {
        for child in named(node) {
            self.walk(child, owner, ctx);
        }
    }

    /// Record what an expression, statement or type mentions.
    pub(super) fn walk(&mut self, node: Node, owner: &str, ctx: &Ctx) {
        match node.kind() {
            "comment" | "string_literal" | "char_literal" | "number_literal" => {}
            "type_identifier" => {
                let name = self.text(node);
                if !ctx.generics.contains(name) {
                    self.sink.type_ref(owner, vec![name.to_string()]);
                }
            }
            "qualified_identifier" => {
                let path = self.type_path(node);
                let leaf_is_type = node
                    .child_by_field_name("name")
                    .is_some_and(|n| matches!(n.kind(), "type_identifier" | "template_type"));
                if leaf_is_type {
                    self.sink.type_ref(owner, path);
                } else if path.first().is_some_and(|p| {
                    p.chars().next().is_some_and(char::is_uppercase) || is_constant_name(p)
                }) || path.last().is_some_and(|l| is_constant_name(l))
                {
                    self.sink.value(owner, path);
                }
                if let Some(scope) = node.child_by_field_name("scope")
                    && scope.kind() == "template_type"
                {
                    self.walk_children(scope, owner, ctx);
                }
            }
            "struct_specifier" | "class_specifier" | "union_specifier" | "enum_specifier" => {
                let path = self.type_path(node);
                if !path.is_empty() {
                    self.sink.type_ref(owner, path);
                }
            }
            "call_expression" => self.call(node, owner, ctx),
            "new_expression" => {
                if let Some(ty) = node.child_by_field_name("type") {
                    self.construct(ty, owner);
                    self.walk(ty, owner, ctx);
                }
                for field in ["arguments", "placement", "declarator"] {
                    if let Some(part) = node.child_by_field_name(field) {
                        self.walk(part, owner, ctx);
                    }
                }
            }
            "compound_literal_expression" => {
                if let Some(ty) = node.child_by_field_name("type") {
                    if self.input.cpp {
                        self.construct(ty, owner);
                    }
                    self.walk(ty, owner, ctx);
                }
                if let Some(value) = node.child_by_field_name("value") {
                    self.walk(value, owner, ctx);
                }
            }
            "declaration" => {
                // `Foo foo(1);` constructs a `Foo`.
                if self.input.cpp
                    && let Some(ty) = node.child_by_field_name("type")
                    && field_all(node, "declarator").iter().any(|d| {
                        d.kind() == "init_declarator"
                            && d.child_by_field_name("value").is_some_and(|v| {
                                matches!(v.kind(), "argument_list" | "initializer_list")
                            })
                    })
                {
                    self.construct(ty, owner);
                }
                self.walk_children(node, owner, ctx);
            }
            "field_initializer" => {
                // `: Base(x), member_(y)`: a base class is a constructor call.
                if let Some(first) = node.named_child(0)
                    && first.kind() == "field_identifier"
                {
                    let name = self.text(first);
                    if name.chars().next().is_some_and(char::is_uppercase) {
                        self.sink.type_ref(owner, vec![name.to_string()]);
                    }
                }
                for child in named(node).into_iter().skip(1) {
                    self.walk(child, owner, ctx);
                }
            }
            "field_expression" => {
                if let Some(argument) = node.child_by_field_name("argument") {
                    self.walk(argument, owner, ctx);
                }
            }
            "identifier" => {
                let name = self.text(node);
                if is_constant_name(name) {
                    self.sink.value(owner, vec![name.to_string()]);
                }
            }
            "preproc_def" | "preproc_function_def" => {}
            "lambda_expression" | "ERROR" | "compound_statement" => {
                self.walk_children(node, owner, ctx);
            }
            _ => self.walk_children(node, owner, ctx),
        }
    }

    /// `Type(args)`, `new Type(args)`, `Type name(args);`: a call of the
    /// constructor, which is the method named like its class.
    pub(super) fn construct(&mut self, ty: Node, owner: &str) {
        let path = self.type_path(ty);
        if let Some(last) = path.last().cloned() {
            let mut constructor = path;
            constructor.push(last);
            self.sink.call(owner, constructor, false, None, ty);
        }
    }

    pub(super) fn call(&mut self, node: Node, owner: &str, ctx: &Ctx) {
        let function = node.child_by_field_name("function");
        if let Some(function) = function {
            match function.kind() {
                "identifier" | "qualified_identifier" | "template_function" => {
                    let path = self.callee_path(function);
                    if !path.is_empty() {
                        // `std::` and the like are never the repository's;
                        // the resolver says so by finding nothing.
                        self.sink.call(owner, path, false, None, function);
                    }
                    if function.kind() == "qualified_identifier" {
                        self.walk(function, owner, ctx);
                    }
                }
                "field_expression" => {
                    let field = function.child_by_field_name("field");
                    let argument = function.child_by_field_name("argument");
                    if let Some(field) = field {
                        let path = self.callee_path(field);
                        let name = if path.is_empty() {
                            vec![self.text(field).to_string()]
                        } else {
                            path
                        };
                        let name = vec![name.last().cloned().unwrap_or_default()];
                        if argument.is_some_and(|a| a.kind() == "this") {
                            self.sink
                                .call(owner, name, true, ctx.class.as_deref(), field);
                        } else if !name[0].is_empty() {
                            self.sink.call(owner, name, true, None, field);
                        }
                    }
                    if let Some(argument) = argument {
                        self.walk(argument, owner, ctx);
                    }
                }
                _ => self.walk(function, owner, ctx),
            }
        }
        if let Some(arguments) = node.child_by_field_name("arguments") {
            self.walk(arguments, owner, ctx);
        }
    }
}
