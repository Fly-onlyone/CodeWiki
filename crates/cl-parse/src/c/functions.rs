//! How the walk reads a function definition: its signature, its body and its calls.

use super::*;

impl<'a> Extractor<'a, '_> {
    pub(super) fn function(&mut self, node: Node, outer: Node, ctx: &Ctx) {
        self.function_in(node, outer, ctx, None);
    }

    /// A function definition, a member's or a free one's.
    pub(super) fn function_in(
        &mut self,
        node: Node,
        outer: Node,
        ctx: &Ctx,
        template: Option<&Template>,
    ) {
        let Some(declarator) = node.child_by_field_name("declarator") else {
            return;
        };
        let Some(declared) = self.declared(declarator) else {
            return;
        };
        let body = node.child_by_field_name("body");
        let has_type = node.child_by_field_name("type").is_some();
        // `TEST(Suite, Name) { ... }`, a macro the grammar reads as a function.
        if !ctx.in_class
            && !has_type
            && let Some((_, framework)) = FUNCTION_TESTS.iter().find(|(m, _)| *m == declared.name)
            && let Some(function) = declared.function
        {
            return self.function_test(node, function, framework, &declared.name, ctx);
        }
        let Some(function) = declared.function.or_else(|| {
            // `operator bool() const { ... }` has no function declarator.
            (declared.special && declarator.kind() == "operator_cast").then_some(declarator)
        }) else {
            return;
        };
        // `DECLARE_THING(x) { ... }`: a macro, not a function.
        if !has_type
            && !declared.special
            && declared.qualifier.is_empty()
            && !ctx.in_class
            && is_macro_name(&declared.name)
        {
            if let Some(body) = body {
                self.walk(body, &ctx.scope, ctx);
            }
            return;
        }
        let end = [
            body.map(|b| b.start_byte()),
            named(node)
                .into_iter()
                .find(|c| c.kind() == "field_initializer_list")
                .map(|c| c.start_byte()),
        ]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or_else(|| node.end_byte());
        let signature = self.signature(outer, end);
        let doc = self.doc(outer);
        let definition = body.is_some()
            || named(node)
                .iter()
                .any(|c| c.kind() == "default_method_clause");
        self.callable(
            node,
            &declared,
            function,
            signature,
            doc,
            !definition,
            ctx,
            template,
        );
        let owner = self.owner_of(&declared, ctx);
        if declared.specialization {
            // A specialization names nothing new; its calls belong to the
            // primary.
            if let Some(body) = body {
                self.walk(body, &owner, ctx);
            }
            return;
        }
        let mut inner = ctx.clone();
        inner.class = self.class_of(&declared, ctx);
        for child in named(node) {
            if Some(child.id()) == body.map(|b| b.id()) || child.kind() == "comment" {
                continue;
            }
            self.walk(child, &owner, &inner);
        }
        if let Some(body) = body {
            self.walk(body, &owner, &inner);
        }
    }

    /// The qualified name of the symbol a function declarator makes.
    pub(super) fn owner_of(&self, declared: &Declared, ctx: &Ctx) -> String {
        match declared.qualifier.last() {
            Some(class) if !ctx.in_class => {
                format!("{}::{class}::{}", ctx.scope, declared.name)
            }
            _ => format!("{}::{}", ctx.scope, declared.name),
        }
    }

    pub(super) fn class_of(&self, declared: &Declared, ctx: &Ctx) -> Option<String> {
        match declared.qualifier.last() {
            Some(class) if !ctx.in_class => Some(format!("{}::{class}", ctx.scope)),
            _ => ctx.class.clone(),
        }
    }

    /// Record a function or method symbol.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn callable(
        &mut self,
        node: Node,
        declared: &Declared,
        function: Node,
        signature: String,
        doc: String,
        only_declared: bool,
        ctx: &Ctx,
        template: Option<&Template>,
    ) {
        if declared.specialization || declared.name.is_empty() {
            return;
        }
        let _ = function;
        let outline = declared.qualifier.last().filter(|_| !ctx.in_class);
        let method = ctx.in_class || outline.is_some();
        let scope = match outline {
            Some(class) => format!("{}::{class}", ctx.scope),
            None => ctx.scope.clone(),
        };
        let kind = if method {
            SymbolKind::Method
        } else {
            SymbolKind::Function
        };
        let mut visibility = self.visibility(node, ctx);
        if outline.is_some() {
            // Whatever the class says about it; the scan reads the access
            // from the declaration in the header.
            visibility = Visibility::Public;
        }
        // `virtual` is a keyword the grammar leaves unnamed.
        let virtual_ = (0..node.child_count())
            .filter_map(|i| node.child(i))
            .any(|c| c.kind() == "virtual");
        let mut attrs = Vec::new();
        if only_declared {
            attrs.push(DECLARATION_ATTR.to_string());
        }
        if declared.special {
            attrs.push(if declared.name.starts_with('~') {
                "destructor".to_string()
            } else if declared.name.starts_with("operator") {
                "operator".to_string()
            } else {
                "special".to_string()
            });
        }
        if virtual_ {
            attrs.push("virtual".to_string());
        }
        if let Some(class) = outline {
            attrs.push(format!("{OUTLINE_ATTR}{class}"));
        }
        let name = declared.name.clone();
        let symbol = self.sink.symbol(&scope, &name, kind, node);
        symbol.visibility = visibility;
        symbol.signature = signature;
        symbol.doc = doc;
        symbol.attrs = attrs;
        // The span of a member written inside a template covers the template.
        if let Some(template) = template {
            symbol.start_line = template.node.start_position().row as u32 + 1;
        }
        let mut copy = symbol.clone();
        self.finish(&mut copy, ctx, template);
        let last = self.sink.out.symbols.len() - 1;
        self.sink.out.symbols[last] = copy;
    }

    pub(super) fn signature(&self, outer: Node, end: usize) -> String {
        collapse(self.sink.between(outer.start_byte(), end))
    }
}
