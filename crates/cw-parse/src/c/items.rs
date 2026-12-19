//! How the walk goes through the items of a file or a scope.

use super::*;

impl<'a> Extractor<'a, '_> {
    /// The declarations that stand directly inside `parent`: a file, a
    /// namespace, a linkage block or a branch of the preprocessor.
    pub(super) fn items(&mut self, parent: Node, ctx: &Ctx) {
        let children = named(parent);
        let mut i = 0;
        while i < children.len() {
            let node = children[i];
            i += 1;
            // `TEST_CASE("x") { ... }` is a call and a block side by side.
            if node.kind() == "expression_statement"
                && let Some(call) = node
                    .named_child(0)
                    .filter(|c| c.kind() == "call_expression")
                && let Some(next) = children.get(i).filter(|n| n.kind() == "compound_statement")
                && self.block_test(node, call, *next, ctx)
            {
                i += 1;
                continue;
            }
            self.item(node, ctx);
        }
    }

    pub(super) fn item(&mut self, node: Node, ctx: &Ctx) {
        match node.kind() {
            "preproc_include" => self.include(node),
            "preproc_def" | "preproc_function_def" => self.define(node, ctx),
            "preproc_if" | "preproc_ifdef" | "preproc_elif" | "preproc_elifdef"
            | "preproc_else" => {
                // Every branch is read; no condition is evaluated.
                let condition = node.child_by_field_name("condition").map(|c| c.id());
                let name = node.child_by_field_name("name").map(|c| c.id());
                let alternative = node.child_by_field_name("alternative").map(|c| c.id());
                // The children are listed once for the branch: listed again
                // for each child, an umbrella header of n includes cost n².
                let siblings = named(node);
                #[cfg(test)]
                SIBLINGS_LISTED.with(|n| n.set(n.get() + siblings.len()));
                for (at, &child) in siblings.iter().enumerate() {
                    if Some(child.id()) == condition || Some(child.id()) == name {
                        continue;
                    }
                    if Some(child.id()) == alternative {
                        self.item(child, ctx);
                    } else {
                        self.items_of(&siblings, at, ctx);
                    }
                }
            }
            "namespace_definition" => self.namespace(node, ctx),
            "linkage_specification" => {
                if let Some(body) = node.child_by_field_name("body") {
                    if body.kind() == "declaration_list" {
                        self.items(body, ctx);
                    } else {
                        self.item(body, ctx);
                    }
                }
            }
            "template_declaration" => self.template(node, ctx),
            "function_definition" => self.function(node, node, ctx),
            "declaration" => self.declaration(node, node, ctx),
            "type_definition" => self.typedef(node, ctx),
            "alias_declaration" => self.alias(node, node, ctx),
            "class_specifier" | "struct_specifier" | "union_specifier" | "enum_specifier" => {
                self.type_spec(node, node, ctx, None);
            }
            "ERROR" => {
                // A construct the grammar lost: read what still stands.
                for child in named(node) {
                    self.item(child, ctx);
                }
            }
            _ => {}
        }
    }

    /// One child of a preprocessor branch, `siblings[at]`: a single
    /// declaration.
    pub(super) fn items_of(&mut self, siblings: &[Node], at: usize, ctx: &Ctx) {
        let node = siblings[at];
        // Consecutive children of a branch may be a test macro and its block.
        if node.kind() == "expression_statement"
            && let Some(call) = node
                .named_child(0)
                .filter(|c| c.kind() == "call_expression")
            && let Some(next) = siblings
                .get(at + 1)
                .filter(|n| n.kind() == "compound_statement")
            && self.block_test(node, call, *next, ctx)
        {
            return;
        }
        if node.kind() == "compound_statement"
            && at > 0
            && siblings[at - 1].kind() == "expression_statement"
            && siblings[at - 1]
                .named_child(0)
                .filter(|c| c.kind() == "call_expression")
                .and_then(|c| c.child_by_field_name("function"))
                .is_some_and(|f| {
                    BLOCK_TESTS.contains(&self.text(f))
                        || FUNCTION_TESTS.iter().any(|(m, _)| *m == self.text(f))
                })
        {
            return;
        }
        self.item(node, ctx);
    }

    pub(super) fn namespace(&mut self, node: Node, ctx: &Ctx) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut inner = ctx.clone();
        match node.child_by_field_name("name") {
            Some(name) => {
                for part in self.text(name).split("::") {
                    inner.namespace.push(part.trim().to_string());
                }
            }
            None => inner.anonymous = true,
        }
        self.items(body, &inner);
    }

    /// `template <...> declaration`: the declaration inside, as a template.
    pub(super) fn template(&mut self, node: Node, ctx: &Ctx) {
        let mut inner = ctx.clone();
        let parameters = node.child_by_field_name("parameters");
        let mut specialization = false;
        if let Some(list) = parameters {
            specialization = list.named_child_count() == 0;
            for parameter in named(list) {
                if let Some(name) = self.template_parameter_name(parameter) {
                    inner.generics.insert(name);
                }
            }
        }
        for child in named(node) {
            if Some(child.id()) == parameters.map(|p| p.id()) {
                continue;
            }
            let template = Template {
                node,
                specialization,
            };
            match child.kind() {
                "function_definition" => self.function_in(child, node, &inner, Some(&template)),
                "declaration" => self.declaration_in(child, node, &inner, Some(&template)),
                "alias_declaration" => self.alias(child, node, &inner),
                "class_specifier" | "struct_specifier" | "union_specifier" | "enum_specifier" => {
                    self.type_spec(child, node, &inner, Some(&template));
                }
                "template_declaration" => self.template(child, &inner),
                _ => {}
            }
        }
    }

    pub(super) fn template_parameter_name(&self, parameter: Node) -> Option<String> {
        for child in named(parameter) {
            if matches!(child.kind(), "type_identifier" | "identifier") {
                return Some(self.text(child).to_string());
            }
        }
        parameter
            .child_by_field_name("declarator")
            .map(|d| self.text(d).to_string())
    }
}
