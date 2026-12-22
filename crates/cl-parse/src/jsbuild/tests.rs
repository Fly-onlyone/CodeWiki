use super::*;

fn reader<'a>(files: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |path| {
        files
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, t)| t.to_string())
    }
}

#[test]
fn jsonc_loses_comments_and_trailing_commas_but_not_strings() {
    let text = "{\n // line\n \"a\": \"x // not a comment\", /* block */\n \"b\": [1, 2,],\n}\n";
    let value = parse_jsonc(text).unwrap();
    assert_eq!(value["a"], "x // not a comment");
    assert_eq!(value["b"], serde_json::json!([1, 2]));
    assert!(parse_jsonc("\u{feff}{\"a\": 1}").is_some());
    assert!(parse_jsonc("{\"a\": ").is_none());
}

#[test]
fn paths_pick_the_longest_prefix_and_try_every_target() {
    let files = [(
        "web/tsconfig.json",
        r#"{ "compilerOptions": { "baseUrl": ".", "paths": {
                "@/*": ["src/*"], "@/ui/*": ["lib/ui/*", "src/ui/*"], "~config": ["config/index.ts"] } } }"#,
    )];
    let config = read_tsconfig("web/tsconfig.json", &reader(&files)).unwrap();
    let hit = config.lookup("@/store/cart");
    assert!(hit.alias);
    assert_eq!(hit.candidates[0], "web/src/store/cart");
    let ui = config.lookup("@/ui/Button");
    assert_eq!(
        ui.candidates[..2],
        ["web/lib/ui/Button", "web/src/ui/Button"]
    );
    assert_eq!(
        config.lookup("~config").candidates[0],
        "web/config/index.ts"
    );
    // `baseUrl` makes a bare specifier a path of the folder.
    let bare = config.lookup("utils/text");
    assert!(!bare.alias);
    assert_eq!(bare.candidates, ["web/utils/text"]);
    assert!(config.lookup("./local").candidates.is_empty());
}

#[test]
fn extends_follows_files_and_packages_and_skips_what_is_missing() {
    let files = [
        (
            "app/tsconfig.json",
            r#"{ "extends": ["@tsconfig/node20/tsconfig.json", "../tsconfig.base", "@missing/preset"],
                     "compilerOptions": { "paths": { "@app/*": ["./src/*"] } } }"#,
        ),
        (
            "tsconfig.base.json",
            r#"{ "compilerOptions": { "baseUrl": "." } }"#,
        ),
        (
            "node_modules/@tsconfig/node20/tsconfig.json",
            r#"{ "compilerOptions": { "paths": { "x/*": ["y/*"] } } }"#,
        ),
    ];
    let config = read_tsconfig("app/tsconfig.json", &reader(&files)).unwrap();
    // The file's own `paths` replace the inherited ones, as TypeScript does.
    assert_eq!(config.paths.len(), 1);
    assert_eq!(config.base_url.as_deref(), Some(""));
    // `baseUrl` from the parent (the repository root) is what targets follow.
    assert_eq!(config.lookup("@app/a").candidates[0], "src/a");
    // Without a `baseUrl`, targets are relative to the config that wrote them.
    let own = [
        ("pkg/tsconfig.json", r#"{ "extends": "./base.json" }"#),
        (
            "pkg/base.json",
            r#"{ "compilerOptions": { "paths": { "@/*": ["src/*"] } } }"#,
        ),
    ];
    let config = read_tsconfig("pkg/tsconfig.json", &reader(&own)).unwrap();
    assert_eq!(config.lookup("@/a").candidates, ["pkg/src/a"]);
}

#[test]
fn the_nearest_config_applies_and_references_change_nothing() {
    let tsconfigs = [
        (
            "tsconfig.json",
            r#"{ "references": [{ "path": "./packages/a" }], "compilerOptions": { "paths": { "@/*": ["root/*"] } } }"#,
        ),
        (
            "packages/a/tsconfig.json",
            r#"{ "compilerOptions": { "paths": { "@/*": ["src/*"] } } }"#,
        ),
    ];
    let paths: Vec<String> = tsconfigs.iter().map(|(p, _)| p.to_string()).collect();
    let repo = JsRepo::read(&paths, &reader(&tsconfigs));
    assert_eq!(
        repo.config_for("packages/a/src/x.ts").unwrap().dir,
        "packages/a"
    );
    assert_eq!(repo.config_for("scripts/y.ts").unwrap().dir, "");
    assert!(
        repo.config_for("packages/a/src/x.ts")
            .unwrap()
            .lookup("@/q")
            .candidates[0]
            .starts_with("packages/a/src")
    );
}

#[test]
fn a_workspace_lists_its_members_and_names_their_entries() {
    let files = [
        (
            "package.json",
            r#"{ "name": "root", "workspaces": ["packages/*", "!packages/old"] }"#,
        ),
        (
            "packages/ui/package.json",
            r#"{ "name": "@acme/ui", "exports": { ".": { "types": "./dist/index.d.ts", "import": "./dist/index.js" }, "./button": "./dist/button.js" } }"#,
        ),
        ("packages/ui/src/index.ts", ""),
        ("packages/ui/src/button.ts", ""),
        ("packages/old/package.json", r#"{ "name": "old" }"#),
        (
            "packages/web/package.json",
            r#"{ "name": "web", "main": "src/main.ts" }"#,
        ),
        ("packages/web/src/main.ts", ""),
    ];
    let paths: Vec<String> = files.iter().map(|(p, _)| p.to_string()).collect();
    let repo = JsRepo::read(&paths, &reader(&files));
    let names: Vec<&str> = repo
        .members()
        .iter()
        .map(|(p, _)| p.name.as_str())
        .collect();
    assert_eq!(names, ["@acme/ui", "web"]);
    let set: HashSet<&str> = paths.iter().map(String::as_str).collect();
    assert_eq!(
        repo.resolve_member(&set, "@acme/ui").as_deref(),
        Some("packages/ui/src/index.ts")
    );
    assert_eq!(
        repo.resolve_member(&set, "@acme/ui/button").as_deref(),
        Some("packages/ui/src/button.ts")
    );
    assert_eq!(
        repo.resolve_member(&set, "web").as_deref(),
        Some("packages/web/src/main.ts")
    );
    assert_eq!(repo.resolve_member(&set, "old"), None);
    assert_eq!(repo.resolve_member(&set, "@acme/uix"), None);
    // `workspaces` as an object, and no workspace without a list.
    let object = [
        (
            "package.json",
            r#"{ "workspaces": { "packages": ["apps/*"] } }"#,
        ),
        ("apps/a/package.json", r#"{ "name": "a" }"#),
    ];
    let paths: Vec<String> = object.iter().map(|(p, _)| p.to_string()).collect();
    let repo = JsRepo::read(&paths, &reader(&object));
    assert_eq!(repo.members().len(), 1);
}

#[test]
fn a_package_that_two_workspaces_list_belongs_to_the_first() {
    let mut files: Vec<(String, String)> = vec![
        (
            "package.json".to_string(),
            r#"{ "workspaces": ["packages/*"] }"#.to_string(),
        ),
        (
            "packages/package.json".to_string(),
            r#"{ "name": "group", "workspaces": ["*"] }"#.to_string(),
        ),
    ];
    for i in 0..400 {
        files.push((
            format!("packages/p{i:03}/package.json"),
            format!(r#"{{ "name": "p{i:03}" }}"#),
        ));
    }
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let paths: Vec<String> = files.iter().map(|(p, _)| p.to_string()).collect();
    let repo = JsRepo::read(&paths, &reader(&files));
    let members = repo.members();
    // The root workspace lists every package first; the other workspace
    // lists nothing that is not taken, and not its own package.
    assert_eq!(members.len(), 400);
    assert!(members.iter().all(|(_, root)| root.is_empty()));
    assert_eq!(members[0].0.name, "p000");
    assert_eq!(members[399].0.name, "p399");
}

#[test]
fn a_specifier_names_the_longest_member_and_the_later_of_two_with_one_name() {
    let files = [
        ("package.json", r#"{ "workspaces": ["packages/*"] }"#),
        ("packages/a/package.json", r#"{ "name": "@acme" }"#),
        ("packages/a/src/index.ts", ""),
        ("packages/ui/package.json", r#"{ "name": "@acme/ui" }"#),
        ("packages/ui/src/index.ts", ""),
        ("packages/ui/src/button.ts", ""),
        ("packages/x/package.json", r#"{ "name": "dup" }"#),
        ("packages/x/src/index.ts", ""),
        ("packages/y/package.json", r#"{ "name": "dup" }"#),
        ("packages/y/src/index.ts", ""),
        ("packages/z/package.json", r#"{ "name": "" }"#),
        ("packages/z/src/index.ts", ""),
    ];
    let paths: Vec<String> = files.iter().map(|(p, _)| p.to_string()).collect();
    let repo = JsRepo::read(&paths, &reader(&files));
    let set: HashSet<&str> = paths.iter().map(String::as_str).collect();
    let named = |spec: &str| repo.resolve_member(&set, spec);
    assert_eq!(named("@acme").as_deref(), Some("packages/a/src/index.ts"));
    assert_eq!(
        named("@acme/ui").as_deref(),
        Some("packages/ui/src/index.ts")
    );
    assert_eq!(
        named("@acme/ui/button").as_deref(),
        Some("packages/ui/src/button.ts")
    );
    assert_eq!(named("dup").as_deref(), Some("packages/y/src/index.ts"));
    assert_eq!(named("dup/").as_deref(), Some("packages/y/src/index.ts"));
    assert_eq!(named("dupe"), None);
    assert_eq!(named("@acme/other"), None);
    assert_eq!(named(""), None);
    assert_eq!(named("/src"), None);
}

#[test]
fn pnpm_workspace_yaml_lists_globs_in_block_and_flow_form() {
    let block = "# comment\npackages:\n  - 'packages/*'\n  - \"apps/**\"  # all apps\n  - '!**/test/**'\n\ncatalog:\n  react: ^18\n";
    assert_eq!(
        parse_pnpm_workspace(block),
        ["packages/*", "apps/**", "!**/test/**"]
    );
    assert_eq!(
        parse_pnpm_workspace("packages: ['a', \"b/*\"]\n"),
        ["a", "b/*"]
    );
    assert!(parse_pnpm_workspace("catalog:\n  - x\n").is_empty());
    assert!(glob_matches("packages/*", "packages/ui"));
    assert!(!glob_matches("packages/*", "packages/ui/deep"));
    assert!(glob_matches("apps/**", "apps/a/b"));
    assert!(glob_matches("**/test/**", "x/test/y"));
}

#[test]
fn the_package_manager_comes_from_the_field_then_the_lock_then_npm() {
    let files = [
        (
            "package.json",
            r#"{ "name": "root", "packageManager": "pnpm@9.1.0", "workspaces": ["packages/*"] }"#,
        ),
        ("pnpm-lock.yaml", "lockfileVersion: '9.0'\n"),
        ("packages/a/package.json", r#"{ "name": "a" }"#),
        ("other/package.json", r#"{ "name": "o" }"#),
        ("other/yarn.lock", "# yarn lockfile v1\n"),
        ("berry/package.json", r#"{ "name": "b" }"#),
        ("berry/yarn.lock", "__metadata:\n  version: 8\n"),
        (
            "bun/package.json",
            r#"{ "name": "u", "packageManager": "bun@1.1.0" }"#,
        ),
        ("bun/bun.lockb", ""),
        ("plain/package.json", r#"{ "name": "p" }"#),
    ];
    let paths: Vec<String> = files.iter().map(|(p, _)| p.to_string()).collect();
    let repo = JsRepo::read(&paths, &reader(&files));
    let a = repo.manager_of("packages/a");
    assert_eq!(
        (a.manager, a.root.as_str(), a.member.as_deref()),
        (Manager::Pnpm, "", Some("a"))
    );
    assert_eq!(a.lock.as_deref(), Some("pnpm-lock.yaml"));
    assert_eq!(a.install(), "pnpm install --frozen-lockfile");
    // The field names the manager of every folder below it, even where a
    // lock file of another says otherwise.
    let other = repo.manager_of("other");
    assert_eq!(other.manager, Manager::Pnpm);
    let classic_files = [
        ("package.json", "{}"),
        ("yarn.lock", "# yarn lockfile v1\n"),
    ];
    let classic_paths: Vec<String> = classic_files.iter().map(|(p, _)| p.to_string()).collect();
    let classic = JsRepo::read(&classic_paths, &reader(&classic_files)).manager_of("");
    assert_eq!((classic.manager, classic.berry), (Manager::Yarn, false));
    assert_eq!(classic.install(), "yarn install --frozen-lockfile");
    let berry_files = [
        ("package.json", "{}"),
        ("yarn.lock", "__metadata:\n  version: 8\n"),
    ];
    let berry_paths: Vec<String> = berry_files.iter().map(|(p, _)| p.to_string()).collect();
    let berry = JsRepo::read(&berry_paths, &reader(&berry_files)).manager_of("");
    assert!(berry.berry);
    assert_eq!(berry.install(), "yarn install --immutable");
    // `bun.lockb` is binary: it names bun and is not read.
    let bun = repo.manager_of("bun");
    assert_eq!((bun.manager, bun.lock.clone()), (Manager::Bun, None));
    assert_eq!(bun.install(), "bun install");
    let plain = repo.manager_of("plain");
    assert_eq!(plain.manager, Manager::Pnpm); // the root field reaches it
    let none = JsRepo::read(
        &["package.json".to_string()],
        &reader(&[("package.json", "{}")]),
    );
    let m = none.manager_of("");
    assert_eq!((m.manager, m.lock.clone()), (Manager::Npm, None));
    assert_eq!(m.install(), "npm install");
}

#[test]
fn lock_files_give_the_version_pinned() {
    let npm = r#"{ "lockfileVersion": 3, "packages": {
            "": { "name": "root" },
            "node_modules/react": { "version": "18.2.0" },
            "packages/ui/node_modules/react": { "version": "17.0.2" } } }"#;
    let lock = JsLock::read("package-lock.json", npm).unwrap();
    assert_eq!(
        lock.version("", "", "react", "^18").as_deref(),
        Some("18.2.0")
    );
    assert_eq!(
        lock.version("", "packages/ui", "react", "^17").as_deref(),
        Some("17.0.2")
    );
    assert!(JsLock::read("package-lock.json", r#"{ "lockfileVersion": 9 }"#).is_none());

    let pnpm = "lockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    dependencies:\n      react:\n        specifier: ^18.2.0\n        version: 18.2.0\n    devDependencies:\n      vitest:\n        specifier: ^1.6.0\n        version: 1.6.0(@types/node@20.1.0)\n\n  packages/ui:\n    dependencies:\n      '@acme/core':\n        specifier: workspace:*\n        version: link:../core\n      lodash:\n        specifier: ^4\n        version: 4.17.21\n\npackages:\n\n  react@18.2.0:\n    resolution: {integrity: x}\n";
    let lock = JsLock::read("pnpm-lock.yaml", pnpm).unwrap();
    assert_eq!(lock.version("", "", "react", "").as_deref(), Some("18.2.0"));
    assert_eq!(lock.version("", "", "vitest", "").as_deref(), Some("1.6.0"));
    assert_eq!(
        lock.version("", "packages/ui", "lodash", "").as_deref(),
        Some("4.17.21")
    );
    assert_eq!(lock.version("", "", "lodash", ""), None);
    assert!(JsLock::read("pnpm-lock.yaml", "lockfileVersion: 5.4\n").is_none());
    let single = "lockfileVersion: '6.0'\n\ndependencies:\n  react:\n    specifier: ^18\n    version: 18.2.0\n\npackages:\n";
    let lock = JsLock::read("pnpm-lock.yaml", single).unwrap();
    assert_eq!(lock.version("", "", "react", "").as_deref(), Some("18.2.0"));

    let v1 = "# yarn lockfile v1\n\n\"@scope/pkg@^1.0.0\", \"@scope/pkg@^1.1.0\":\n  version \"1.2.3\"\n  resolved \"x\"\n\nreact@^18.0.0:\n  version \"18.2.0\"\n";
    let lock = JsLock::read("yarn.lock", v1).unwrap();
    assert_eq!(
        lock.version("", "", "@scope/pkg", "^1.1.0").as_deref(),
        Some("1.2.3")
    );
    assert_eq!(
        lock.version("", "", "react", "^18.0.0").as_deref(),
        Some("18.2.0")
    );
    let berry = "# This file is generated by running \"yarn install\" inside your project.\n\n__metadata:\n  version: 8\n  cacheKey: 10c0\n\n\"react@npm:^18.2.0\":\n  version: 18.2.0\n  resolution: \"react@npm:18.2.0\"\n";
    let lock = JsLock::read("yarn.lock", berry).unwrap();
    assert_eq!(
        lock.version("", "", "react", "^18.2.0").as_deref(),
        Some("18.2.0")
    );
    assert!(JsLock::read("yarn.lock", "__metadata:\n  version: 1\n").is_none());

    let bun = "{\n  \"lockfileVersion\": 1,\n  \"workspaces\": { \"\": { \"name\": \"root\" }, },\n  \"packages\": {\n    \"react\": [\"react@18.2.0\", \"\", {}, \"sha512-x\"],\n    \"@types/node\": [\"@types/node@20.1.0\", \"\", {}, \"sha\"],\n    \"ui\": [\"ui@workspace:packages/ui\"],\n  }\n}\n";
    let lock = JsLock::read("bun.lock", bun).unwrap();
    assert_eq!(lock.version("", "", "react", "").as_deref(), Some("18.2.0"));
    assert_eq!(
        lock.version("", "", "@types/node", "").as_deref(),
        Some("20.1.0")
    );
    assert_eq!(lock.version("", "", "ui", ""), None);
    assert!(JsLock::read("bun.lockb", "").is_none());
    assert!(JsLock::read("bun.lock", "{ \"lockfileVersion\": 7 }").is_none());
}
