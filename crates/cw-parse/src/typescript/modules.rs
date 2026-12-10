//! Imports and exports of a TypeScript file: the module facts it states.

use tree_sitter::Node;

use super::{Ctx, Extractor, Target};
use crate::lang::{Sink, named, split_qualified};

impl<'a> Extractor<'a> {
    pub(super) fn import(&mut self, node: Node) {
        let require = named(node)
            .into_iter()
            .find(|n| n.kind() == "import_require_clause");
        let Some(source) = node
            .child_by_field_name("source")
            .or_else(|| require.and_then(|r| r.child_by_field_name("source")))
        else {
            return;
        };
        let target = match self.target(&self.string(source)) {
            Target::Module(target) => target,
            Target::Package(package) => return self.import_package(node, &package),
            Target::Unknown => return,
        };
        // The file depends on the module even when a name it imports is not
        // an indexed symbol.
        self.sink.import(target.clone(), "", false, false);
        let join = |name: &str| {
            let mut path = target.clone();
            path.push(name.to_string());
            path
        };
        for clause in named(node) {
            match clause.kind() {
                "import_clause" => {
                    for part in named(clause) {
                        match part.kind() {
                            "identifier" => {
                                let alias = self.sink.text(part);
                                self.sink.import(join("default"), alias, false, false);
                            }
                            "namespace_import" => {
                                if let Some(id) = part.named_child(0) {
                                    let alias = self.sink.text(id);
                                    self.sink.import(target.clone(), alias, false, false);
                                }
                            }
                            "named_imports" => {
                                for spec in named(part) {
                                    let Some(name) = spec.child_by_field_name("name") else {
                                        continue;
                                    };
                                    let name = self.specifier_name(name);
                                    let alias = spec
                                        .child_by_field_name("alias")
                                        .map_or(name.clone(), |a| self.sink.text(a).to_string());
                                    self.sink.import(join(&name), &alias, false, false);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                "import_require_clause" => {
                    if let Some(id) = named(clause).into_iter().find(|n| n.kind() == "identifier") {
                        let alias = self.sink.text(id);
                        self.sink.import(target.clone(), alias, false, false);
                    }
                }
                _ => {}
            }
        }
    }

    /// An import from a package outside the repository, or a re-export of
    /// one: record each name it takes, `default` for the default export and
    /// `*` for all of it.
    pub(super) fn import_package(&mut self, node: Node, package: &str) {
        let mut names: Vec<String> = Vec::new();
        for clause in named(node) {
            match clause.kind() {
                "import_clause" => {
                    for part in named(clause) {
                        match part.kind() {
                            "identifier" => names.push("default".to_string()),
                            "namespace_import" => names.push("*".to_string()),
                            "named_imports" => {
                                for spec in named(part) {
                                    if let Some(name) = spec.child_by_field_name("name") {
                                        names.push(self.specifier_name(name));
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                // `import x = require("package")` takes the whole of it.
                "import_require_clause" | "namespace_export" => names.push("*".to_string()),
                "export_clause" => {
                    for spec in named(clause) {
                        if let Some(name) = spec.child_by_field_name("name") {
                            names.push(self.specifier_name(name));
                        }
                    }
                }
                _ => {}
            }
        }
        // `import "package"` runs it and takes no name.
        if names.is_empty() {
            names.push(String::new());
        }
        for name in names {
            self.sink.import_external(package, &name);
        }
    }

    /// An import or export specifier's name, which may be a string literal.
    pub(super) fn specifier_name(&self, node: Node) -> String {
        if node.kind() == "string" {
            self.string(node)
        } else {
            self.sink.text(node).to_string()
        }
    }

    pub(super) fn export(&mut self, node: Node, ctx: &Ctx) {
        if let Some(source) = node.child_by_field_name("source") {
            return self.reexport(node, source);
        }
        let mut cursor = node.walk();
        let is_default = node.children(&mut cursor).any(|c| c.kind() == "default");
        let at_module = ctx.owner == self.sink.module;
        let default_alias = |sink: &mut Sink, name: &str| {
            // `import x from "./m"` asks for the name `default`.
            let mut path = split_qualified(&sink.module);
            path.push(name.to_string());
            sink.import(path, "default", false, true);
        };
        if let Some(declaration) = node.child_by_field_name("declaration") {
            self.item(declaration, node, true, ctx);
            if is_default
                && at_module
                && let Some(name) = self.name_of(declaration)
            {
                default_alias(&mut self.sink, name);
            }
            return;
        }
        for child in named(node) {
            match child.kind() {
                "comment" | "decorator" => {}
                "export_clause" => {
                    for spec in named(child) {
                        let Some(name) = spec.child_by_field_name("name") else {
                            continue;
                        };
                        let name = self.specifier_name(name);
                        self.exported.insert(format!("{}::{name}", ctx.owner));
                        let alias = spec
                            .child_by_field_name("alias")
                            .map(|a| self.specifier_name(a));
                        if let Some(alias) = alias.filter(|a| *a != name && at_module) {
                            let mut path = split_qualified(&ctx.owner);
                            path.push(name);
                            self.sink.import(path, &alias, false, true);
                        }
                    }
                }
                // `export default <expression>`.
                _ => {
                    if is_default && at_module && child.kind() == "identifier" {
                        let name = self.sink.text(child);
                        self.exported.insert(format!("{}::{name}", ctx.owner));
                        default_alias(&mut self.sink, name);
                    }
                    self.walk(child, ctx);
                }
            }
        }
    }

    /// `export ... from "./m"`.
    pub(super) fn reexport(&mut self, node: Node, source: Node) {
        let target = match self.target(&self.string(source)) {
            Target::Module(target) => target,
            Target::Package(package) => return self.import_package(node, &package),
            Target::Unknown => return,
        };
        self.sink.import(target.clone(), "", false, true);
        let mut selective = false;
        for child in named(node) {
            match child.kind() {
                "export_clause" => {
                    selective = true;
                    for spec in named(child) {
                        let Some(name) = spec.child_by_field_name("name") else {
                            continue;
                        };
                        let name = self.specifier_name(name);
                        let alias = spec
                            .child_by_field_name("alias")
                            .map_or(name.clone(), |a| self.specifier_name(a));
                        let mut path = target.clone();
                        path.push(name);
                        self.sink.import(path, &alias, false, true);
                    }
                }
                "namespace_export" => {
                    selective = true;
                    if let Some(id) = child.named_child(0) {
                        let alias = self.specifier_name(id);
                        self.sink.import(target.clone(), &alias, false, true);
                    }
                }
                _ => {}
            }
        }
        if !selective {
            self.sink.import(target, "", true, true);
        }
    }
}
