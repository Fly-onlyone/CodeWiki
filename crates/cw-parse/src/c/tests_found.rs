//! How the walk finds the tests a file registers: test macros and test classes.

use super::*;

impl<'a> Extractor<'a, '_> {
    pub(super) fn function_test(
        &mut self,
        node: Node,
        function: Node,
        framework: &str,
        macro_name: &str,
        ctx: &Ctx,
    ) {
        let params: Vec<String> = function
            .child_by_field_name("parameters")
            .map(|p| {
                named(p)
                    .into_iter()
                    .map(|c| collapse(self.text(c)))
                    .collect()
            })
            .unwrap_or_default();
        let body = node.child_by_field_name("body");
        let end = body.map_or(node.end_byte(), |b| b.start_byte());
        let signature = collapse(self.sink.between(node.start_byte(), end));
        self.macro_test(node, macro_name, framework, &params, signature, body, ctx);
    }

    /// A test macro written with plain arguments: `TEST(Suite, Name)`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn macro_test(
        &mut self,
        node: Node,
        macro_name: &str,
        framework: &str,
        params: &[String],
        signature: String,
        body: Option<Node>,
        ctx: &Ctx,
    ) {
        let (suite, name) = match (macro_name, params) {
            ("BOOST_AUTO_TEST_CASE", [name]) => (String::new(), name.clone()),
            ("BOOST_FIXTURE_TEST_CASE", [name, fixture, ..]) => (fixture.clone(), name.clone()),
            (_, [first, second, ..]) => (first.clone(), second.clone()),
            _ => return,
        };
        let full = if suite.is_empty() || framework == "boost" {
            name.clone()
        } else {
            format!("{suite}.{name}")
        };
        let symbol_name = if suite.is_empty() || framework == "boost" {
            name.clone()
        } else {
            format!("{suite}_{name}")
        };
        self.test_symbol(
            node,
            &symbol_name,
            signature,
            framework,
            &full,
            &suite,
            body,
            ctx,
        );
    }

    /// `TEST_CASE("name", "[tags]") { ... }`: the call is `call`, the body
    /// is `block`. Returns false when the call is no test macro.
    pub(super) fn block_test(&mut self, node: Node, call: Node, block: Node, ctx: &Ctx) -> bool {
        let Some(function) = call.child_by_field_name("function") else {
            return false;
        };
        let macro_name = self.text(function);
        let Some(arguments) = call.child_by_field_name("arguments") else {
            return false;
        };
        // The C grammar reads `TEST(Suite, Name) { ... }` as a call and a
        // block, as it does `TEST_CASE`.
        if let Some((_, framework)) = FUNCTION_TESTS.iter().find(|(m, _)| *m == macro_name) {
            let params: Vec<String> = named(arguments)
                .into_iter()
                .map(|a| collapse(self.text(a)))
                .collect();
            let signature = collapse(self.sink.between(node.start_byte(), call.end_byte()));
            let before = self.sink.out.symbols.len();
            self.macro_test(
                node,
                macro_name,
                framework,
                &params,
                signature,
                Some(block),
                ctx,
            );
            return self.sink.out.symbols.len() > before;
        }
        if !BLOCK_TESTS.contains(&macro_name) {
            return false;
        }
        let args = named(arguments);
        // `TEST_CASE_METHOD(Fixture, "name")` names the case second.
        let (suite, name_node) = if macro_name == "TEST_CASE_METHOD" {
            (
                args.first().map(|a| self.text(*a).to_string()),
                args.get(1).copied(),
            )
        } else {
            (None, args.first().copied())
        };
        let Some(name_node) = name_node.filter(|n| n.kind() == "string_literal") else {
            return false;
        };
        let name = self.text(name_node).trim_matches('"').to_string();
        let symbol_name = sanitize_test_name(&name);
        if symbol_name.is_empty() {
            return false;
        }
        let framework = "catch";
        let signature = collapse(self.sink.between(node.start_byte(), call.end_byte()));
        let suite = suite.unwrap_or_default();
        self.test_symbol(
            node,
            &symbol_name,
            signature,
            framework,
            &name,
            &suite,
            Some(block),
            ctx,
        );
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn test_symbol(
        &mut self,
        node: Node,
        symbol_name: &str,
        signature: String,
        framework: &str,
        full: &str,
        suite: &str,
        body: Option<Node>,
        ctx: &Ctx,
    ) {
        let end = body.map_or(node.end_position().row, |b| b.end_position().row);
        let symbol = self
            .sink
            .symbol(&ctx.scope, symbol_name, SymbolKind::Function, node);
        symbol.end_line = end as u32 + 1;
        symbol.signature = signature;
        symbol.attrs = vec![
            TEST_ATTR.to_string(),
            format!("{TEST_FRAMEWORK_ATTR}{framework}"),
            format!("{TEST_NAME_ATTR}{full}"),
        ];
        if !suite.is_empty() {
            symbol.attrs.push(format!("{TEST_SUITE_ATTR}{suite}"));
        }
        symbol.visibility = Visibility::Private;
        let owner = symbol.qualified.clone();
        if let Some(body) = body {
            self.walk(body, &owner, ctx);
        }
    }
}
