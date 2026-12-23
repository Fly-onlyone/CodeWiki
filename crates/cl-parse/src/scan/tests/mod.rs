//! Tests of the repository scan.

use super::*;
use cl_core::{Confidence, EdgeKind};
use std::fs;

mod c_cpp;
mod csharp;
mod go;
mod js_ts;
mod jvm;
mod python;
mod removed;

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

/// `Unlisted` must never cover a file the walk lists, or a change to it
/// would be taken for one that cannot change the wiki.
#[test]
fn what_is_told_unlisted_by_its_path_is_never_listed() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, ".codeloreignore", "docs/guide/\n*.snap\n/ROADMAP.md\n");
    let listed = [
        ".codeloreignore",
        ".github/workflows/ci.yml",
        "README.md",
        "docs/notes.md",
        "nested/ROADMAP.md",
        // Only the vault at the root is the wiki.
        "nested/obsidian/note.md",
        "src/lib.rs",
        // A file may have the name of a skipped folder.
        "src/target",
    ];
    let unlisted = [
        ".idea/workspace.xml",
        "ROADMAP.md",
        "crates/app/target/debug/out.rs",
        "docs/guide/README.md",
        "docs/guide/the-app/review.md",
        "node_modules/pkg/index.js",
        "obsidian/01-Core/Note.md",
        "obsidian/_HOME.md",
        "src/case.snap",
        "target/debug/junk.rs",
    ];
    for path in listed.iter().chain(&unlisted) {
        write(r, path, "text\n");
    }
    // The fixture wrote over the ignore file.
    write(r, ".codeloreignore", "docs/guide/\n*.snap\n/ROADMAP.md\n");

    assert_eq!(list_files(r).unwrap(), listed);
    let rules = Unlisted::read(r);
    for path in listed {
        assert!(!rules.covers(path), "{path} is listed");
    }
    for path in unlisted {
        assert!(rules.covers(path), "{path} is never listed");
    }
    // A path that a commit deleted is judged by its name too.
    assert!(rules.covers("docs/guide/gone.md"));
    assert!(!rules.covers("src/gone.rs"));
    assert!(rules.covers("sub/.git"));
    assert!(!rules.covers(""));

    // Without an ignore file only the fixed rules hold.
    let bare = tempfile::tempdir().unwrap();
    let rules = Unlisted::read(bare.path());
    assert!(!rules.covers("docs/guide/README.md"));
    assert!(rules.covers("obsidian/_HOME.md"));
    assert!(rules.covers(".vscode/settings.json"));
}

/// A repository set up by CodeWiki keeps its `.codewikiignore`, at the root
/// and in folders below it, and `.codeloreignore` adds to it.
#[test]
fn the_legacy_ignore_file_is_honoured_beside_the_new_one() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    for path in [
        "src/lib.rs",
        "docs/guide/README.md",
        "src/case.snap",
        "web/dist/app.js",
        "web/src/app.ts",
    ] {
        write(r, path, "text\n");
    }
    write(r, ".codewikiignore", "docs/guide/\n");
    write(r, ".codeloreignore", "*.snap\n");
    write(r, "web/.codewikiignore", "dist/\n");

    assert_eq!(
        list_files(r).unwrap(),
        [
            ".codeloreignore",
            ".codewikiignore",
            "src/lib.rs",
            "web/.codewikiignore",
            "web/src/app.ts",
        ]
    );
    let rules = Unlisted::read(r);
    assert!(rules.covers("docs/guide/README.md"));
    assert!(rules.covers("src/case.snap"));
    assert!(!rules.covers("src/lib.rs"));
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(
        r,
        "crates/util/Cargo.toml",
        "[package]\nname = \"my-util\"\n[dependencies]\nserde = \"1\"\n",
    );
    write(
        r,
        "crates/util/src/lib.rs",
        "//! Utilities.\npub mod text;\npub use text::{Label, shout};\npub trait Named { fn name(&self) -> String; }\n",
    );
    write(
        r,
        "crates/util/src/text.rs",
        "use serde::Serialize;\npub fn shout(s: &str) -> String { s.to_uppercase() }\npub struct Label;\n",
    );
    write(
        r,
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\n[dependencies]\nmy-util = { path = \"../util\" }\n",
    );
    write(
        r,
        "crates/app/src/main.rs",
        "use my_util::{Label, Named, shout};\nstruct App { label: Label }\nimpl Named for App { fn name(&self) -> String { shout(\"app\") } }\nfn main() { let a = App { label: Label }; a.name(); }\n",
    );
    write(r, "obsidian/_HOME.md", "# Home\n");
    write(r, "target/debug/junk.rs", "fn junk() {}\n");
    write(r, "README.md", "# Demo\n");
    dir
}

#[test]
fn scans_fixture_repository() {
    let dir = fixture();
    let facts = scan_repo(dir.path()).unwrap();

    let paths: Vec<&str> = facts.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"README.md"));
    assert!(
        !paths
            .iter()
            .any(|p| p.starts_with("obsidian/") || p.starts_with("target/"))
    );

    let names: Vec<&str> = facts.crates.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["app", "my_util"]);

    let has = |q: &str| facts.symbols.iter().any(|s| s.qualified == q);
    assert!(has("my_util") && has("my_util::text") && has("my_util::text::shout"));
    assert!(has("app::App") && has("app::App::name") && has("app::main"));
    let root = facts
        .symbols
        .iter()
        .find(|s| s.qualified == "my_util")
        .unwrap();
    assert_eq!(root.doc, "Utilities.");

    let edge = |src: &str, dst: &str, kind: EdgeKind| {
        facts
            .edges
            .iter()
            .find(|e| e.src == src && e.dst == dst && e.kind == kind)
            .map(|e| e.confidence)
    };
    // `shout` is reached through the `pub use` re-export in lib.rs.
    assert_eq!(
        edge("app::App::name", "my_util::text::shout", EdgeKind::Calls),
        Some(Confidence::High)
    );
    assert_eq!(
        edge("app::App", "my_util::Named", EdgeKind::Implements),
        Some(Confidence::High)
    );
    assert_eq!(
        edge("app::App", "my_util::text::Label", EdgeKind::References),
        Some(Confidence::High)
    );
    assert!(edge("app::main", "app::App::name", EdgeKind::Calls).is_some());
    assert!(
        edge(
            "file:crates/app/src/main.rs",
            "file:crates/util/src/text.rs",
            EdgeKind::Imports
        )
        .is_some()
    );
    assert!(edge("my_util", "my_util::text", EdgeKind::Declares).is_some());

    assert_eq!(
        facts.external_uses,
        vec![ExternalUse {
            file: "crates/util/src/text.rs".into(),
            krate: "serde".into(),
            names: vec!["Serialize".into()],
        }]
    );
}

#[test]
fn scan_is_deterministic() {
    let dir = fixture();
    let a = scan_repo(dir.path()).unwrap();
    let b = scan_repo(dir.path()).unwrap();
    assert_eq!(a.symbols, b.symbols);
    assert_eq!(a.edges, b.edges);
    assert_eq!(a.files, b.files);
}

/// Scan `files` as a repository and return the facts with two lookups.
fn scan_files(files: &[(&str, &str)]) -> RepoFacts {
    let dir = tempfile::tempdir().unwrap();
    for (rel, text) in files {
        write(dir.path(), rel, text);
    }
    scan_repo(dir.path()).unwrap()
}

#[test]
fn the_workflow_files_are_read_in_path_order() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(
        r,
        ".github/workflows/b.yaml",
        "on: push\njobs:\n  one: {}\n",
    );
    write(
        r,
        ".github/workflows/a.yml",
        "name: A\non: push\njobs:\n  build:\n    runs-on: x\n  test:\n    needs: build\n",
    );
    write(r, ".github/workflows/notes.md", "not a workflow\n");
    write(r, ".github/workflows/sub/c.yml", "on: push\n");
    write(r, ".github/dependabot.yml", "version: 2\n");
    fs::write(r.join(".github/workflows/z.yml"), [0xff, 0xfe, 0x00, 0x9f]).unwrap();
    let facts = scan_repo(r).unwrap();
    let paths: Vec<&str> = facts.workflows.iter().map(|w| w.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            ".github/workflows/a.yml",
            ".github/workflows/b.yaml",
            ".github/workflows/z.yml"
        ]
    );
    let a = &facts.workflows[0].workflow;
    assert_eq!(a.name.as_deref(), Some("A"));
    assert_eq!(a.jobs[1].needs, ["build"]);
    assert_eq!(facts.workflows[1].workflow.jobs.len(), 1);
    let z = &facts.workflows[2].workflow;
    assert_eq!(z.problem.as_deref(), Some("The file is not UTF-8 text."));
    assert!(z.jobs.is_empty());
}

#[test]
fn a_workflow_file_over_the_limit_gets_a_problem() {
    let dir = tempfile::tempdir().unwrap();
    let big = format!("name: x\n# {}\n", "a".repeat(MAX_WORKFLOW_BYTES));
    write(dir.path(), ".github/workflows/big.yml", &big);
    let facts = scan_repo(dir.path()).unwrap();
    assert_eq!(facts.workflows.len(), 1);
    assert_eq!(
        facts.workflows[0].workflow.problem.as_deref(),
        Some("The file is larger than 512 KB, so it was not read.")
    );
}

#[test]
fn a_workflow_file_has_one_size_whatever_its_line_endings() {
    let dir = tempfile::tempdir().unwrap();
    let line = "# aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let lines = |n: usize| format!("name: x\n{}", format!("{line}\n").repeat(n));
    let fit = (MAX_WORKFLOW_BYTES - 8) / (line.len() + 1);
    for (name, n) in [("fit", fit), ("over", fit + 1000)] {
        let lf = lines(n);
        let crlf = lf.replace('\n', "\r\n");
        write(dir.path(), &format!(".github/workflows/{name}-lf.yml"), &lf);
        write(
            dir.path(),
            &format!(".github/workflows/{name}-crlf.yml"),
            &crlf,
        );
    }
    let facts = scan_repo(dir.path()).unwrap();
    let problems: Vec<(&str, bool)> = facts
        .workflows
        .iter()
        .map(|w| (w.path.as_str(), w.workflow.problem.is_some()))
        .collect();
    assert_eq!(
        problems,
        [
            (".github/workflows/fit-crlf.yml", false),
            (".github/workflows/fit-lf.yml", false),
            (".github/workflows/over-crlf.yml", true),
            (".github/workflows/over-lf.yml", true),
        ]
    );
}

#[test]
fn a_workflow_file_that_is_not_text_and_too_large_is_too_large_in_both_line_endings() {
    let dir = tempfile::tempdir().unwrap();
    let mut lf = vec![0xff_u8];
    lf.extend(std::iter::repeat_n(b'\n', MAX_WORKFLOW_BYTES + 100));
    let crlf: Vec<u8> = lf
        .iter()
        .flat_map(|&b| {
            if b == b'\n' {
                vec![b'\r', b'\n']
            } else {
                vec![b]
            }
        })
        .collect();
    assert!(lf.len() < 2 * MAX_WORKFLOW_BYTES && crlf.len() > 2 * MAX_WORKFLOW_BYTES);
    let small = vec![0xff_u8; 100];
    for (name, bytes) in [("lf", &lf), ("crlf", &crlf), ("small", &small)] {
        let path = dir.path().join(format!(".github/workflows/{name}.yml"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let facts = scan_repo(dir.path()).unwrap();
    let problems: Vec<(&str, &str)> = facts
        .workflows
        .iter()
        .map(|w| (w.path.as_str(), w.workflow.problem.as_deref().unwrap()))
        .collect();
    let large = "The file is larger than 512 KB, so it was not read.";
    assert_eq!(
        problems,
        [
            (".github/workflows/crlf.yml", large),
            (".github/workflows/lf.yml", large),
            (".github/workflows/small.yml", "The file is not UTF-8 text."),
        ]
    );
}

#[test]
fn a_repository_without_workflows_has_none() {
    let facts = scan_files(&[("src/lib.rs", "fn a() {}\n")]);
    assert!(facts.workflows.is_empty());
}

fn edge_of(facts: &RepoFacts, src: &str, dst: &str, kind: EdgeKind) -> Option<Confidence> {
    facts
        .edges
        .iter()
        .find(|e| e.src == src && e.dst == dst && e.kind == kind)
        .map(|e| e.confidence)
}

fn kind_of(facts: &RepoFacts, qualified: &str) -> Option<SymbolKind> {
    facts
        .symbols
        .iter()
        .find(|s| s.qualified == qualified)
        .map(|s| s.kind)
}

#[test]
fn names_do_not_match_across_languages() {
    let facts = scan_files(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\n"),
        (
            "src/lib.rs",
            "pub fn run(x: &Thing) { x.refresh(); }\npub struct Thing;\n",
        ),
        (
            "scripts/job.py",
            "class Job:\n    def refresh(self):\n        pass\n",
        ),
    ]);
    assert_eq!(
        kind_of(&facts, "scripts::job::Job::refresh"),
        Some(SymbolKind::Method)
    );
    assert!(
        !facts
            .edges
            .iter()
            .any(|e| e.src == "demo::run" && e.kind == EdgeKind::Calls)
    );
}

/// What `file` imports from `package`.
fn imported<'a>(facts: &'a RepoFacts, file: &str, package: &str) -> Vec<&'a str> {
    facts
        .external_uses
        .iter()
        .find(|u| u.file == file && u.krate == package)
        .unwrap_or_else(|| panic!("{file} does not use {package}"))
        .names
        .iter()
        .map(String::as_str)
        .collect()
}

#[test]
fn an_outside_package_keeps_the_names_a_file_takes_from_it() {
    let facts = scan_files(&[
        (
            "Cargo.toml",
            "[package]\nname = \"demo\"\n[dependencies]\nserde = \"1\"\naxum = \"0\"\ntokio = \"1\"\n",
        ),
        (
            "src/lib.rs",
            "use axum::extract::{Path, State};\nuse axum::Router as App;\nuse serde::de::{self, Visitor};\nuse serde::Serialize;\nuse tokio;\nuse tokio::sync::*;\n",
        ),
        (
            "tools/fetch.py",
            "import requests\nfrom requests import Session\nfrom requests.adapters import HTTPAdapter as Adapter\nfrom yaml import *\n",
        ),
        (
            "web/app.ts",
            "import React, { useState, useEffect as effect } from \"react\";\nimport * as path from \"lodash\";\nimport \"reflect-metadata\";\nexport { z } from \"zod\";\nimport { Client } from \"@scope/sdk/client\";\n",
        ),
        (
            "src/main/java/p/A.java",
            "package p;\n\nimport org.slf4j.Logger;\nimport org.slf4j.LoggerFactory;\nimport com.google.common.collect.*;\nimport static org.junit.Assert.assertEquals;\n\nclass A {}\n",
        ),
    ]);
    // Rust: the path after the crate, the written name and not its
    // alias; a module is left out when a name inside it is listed.
    assert_eq!(
        imported(&facts, "src/lib.rs", "axum"),
        ["Router", "extract::Path", "extract::State"]
    );
    assert_eq!(
        imported(&facts, "src/lib.rs", "serde"),
        ["Serialize", "de::Visitor"]
    );
    assert_eq!(imported(&facts, "src/lib.rs", "tokio"), ["sync::*"]);

    assert_eq!(
        imported(&facts, "tools/fetch.py", "requests"),
        ["Session", "adapters.HTTPAdapter"]
    );
    assert_eq!(imported(&facts, "tools/fetch.py", "yaml"), ["*"]);

    assert_eq!(
        imported(&facts, "web/app.ts", "react"),
        ["default", "useEffect", "useState"]
    );
    assert_eq!(imported(&facts, "web/app.ts", "lodash"), ["*"]);
    assert!(imported(&facts, "web/app.ts", "reflect-metadata").is_empty());
    assert_eq!(imported(&facts, "web/app.ts", "zod"), ["z"]);
    assert_eq!(imported(&facts, "web/app.ts", "@scope/sdk"), ["Client"]);

    let java = "src/main/java/p/A.java";
    assert_eq!(
        imported(&facts, java, "org.slf4j"),
        ["Logger", "LoggerFactory"]
    );
    assert_eq!(imported(&facts, java, "com.google"), ["common.collect.*"]);
    assert_eq!(imported(&facts, java, "org.junit"), ["Assert.assertEquals"]);
}

#[test]
fn a_call_edge_keeps_the_place_of_the_first_call() {
    let facts = scan_files(&[
        (
            "Cargo.toml",
            "[package]
name = \"demo\"
",
        ),
        (
            "src/lib.rs",
            "pub fn run() {
    last(first());
    middle();
    first();
}
fn first() -> u8 { 0 }
fn middle() {}
fn last(_: u8) {}
pub const LIMIT: u8 = 1;
pub fn read() -> u8 { LIMIT }
",
        ),
    ]);
    let mut calls: Vec<(u32, &str)> = facts
        .edges
        .iter()
        .filter(|e| e.src == "demo::run" && e.kind == EdgeKind::Calls)
        .map(|e| (e.site, e.dst.as_str()))
        .collect();
    calls.sort();
    // `first` is called twice and stands where it is called first.
    let order: Vec<&str> = calls.iter().map(|(_, dst)| *dst).collect();
    assert_eq!(order, ["demo::last", "demo::first", "demo::middle"]);
    assert!(calls.iter().all(|(site, _)| *site > 0));
    // What is no call has no place.
    let read = facts
        .edges
        .iter()
        .find(|e| e.src == "demo::read" && e.dst == "demo::LIMIT")
        .unwrap();
    assert_eq!((read.kind, read.site), (EdgeKind::References, 0));
}

#[test]
fn a_name_matches_a_method_only_in_a_crate_the_caller_depends_on() {
    let call = "pub fn draw(d: gpui::Div) -> gpui::Div { d.size(4.0) }\n";
    let facts = scan_files(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
        ("crates/models/Cargo.toml", "[package]\nname = \"models\"\n"),
        (
            "crates/models/src/lib.rs",
            "pub struct Entry;\nimpl Entry {\n    pub fn size(&self) -> u64 { 0 }\n}\n",
        ),
        // `app` does not depend on `models`: its `size` is gpui's.
        (
            "crates/app/Cargo.toml",
            "[package]\nname = \"app\"\n[dependencies]\ngpui = \"0\"\n",
        ),
        ("crates/app/src/lib.rs", call),
        // `ui` does, under a target table.
        (
            "crates/ui/Cargo.toml",
            "[package]\nname = \"ui\"\n[target.'cfg(windows)'.dependencies]\nmodels = { path = \"../models\" }\n",
        ),
        ("crates/ui/src/lib.rs", call),
    ]);
    let size = "models::Entry::size";
    assert_eq!(edge_of(&facts, "app::draw", size, EdgeKind::Calls), None);
    assert_eq!(
        edge_of(&facts, "ui::draw", size, EdgeKind::Calls),
        Some(Confidence::Low)
    );
}

fn symbol_of<'f>(facts: &'f RepoFacts, qualified: &str) -> &'f Symbol {
    facts
        .symbols
        .iter()
        .find(|s| s.qualified == qualified)
        .unwrap_or_else(|| {
            let all: Vec<&str> = facts.symbols.iter().map(|s| s.qualified.as_str()).collect();
            panic!("no {qualified} in {all:#?}")
        })
}

/// The shape of `codelore-app`: the crate root globs `app`, `app` re-exports
/// some of its children with globs, and every child globs the crate root.
/// Each path that resolves to nothing used to try every alias of the cycle
/// (`app::a0::app::a1::…`) to the depth limit, which never ended on the
/// real crate. The scan runs on a thread so that a regression fails here
/// instead of hanging the test run.
#[test]
fn modules_that_glob_each_other_in_a_cycle_scan_quickly() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path().to_path_buf();
    write(&r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(
        &r,
        "src/main.rs",
        "mod app;\nmod util;\nuse app::*;\nuse util::*;\nfn main() { g0(); }\n",
    );
    write(&r, "src/util.rs", "pub fn helper() {}\npub fn new() {}\n");
    let mut module = String::new();
    for k in 0..5 {
        module.push_str(&format!("mod a{k};\n"));
        write(
            &r,
            &format!("src/app/a{k}.rs"),
            &format!("use crate::*;\npub fn f{k}() {{}}\n"),
        );
    }
    for k in 0..8 {
        module.push_str(&format!("mod p{k};\n"));
        write(
            &r,
            &format!("src/app/p{k}.rs"),
            &format!(
                "use crate::*;\npub fn g{k}() {{\n    helper();\n    f{}();\n    \
                 Rc::new();\n    Thing::new();\n    std::time::Instant::now();\n    \
                 nowhere();\n}}\n",
                k % 5
            ),
        );
    }
    for k in 0..5 {
        module.push_str(&format!("pub(crate) use a{k}::*;\n"));
    }
    for k in 0..8 {
        module.push_str(&format!("pub(crate) use p{k}::*;\n"));
    }
    write(&r, "src/app/mod.rs", &module);

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(scan_repo(&r).unwrap());
    });
    let facts = rx
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("the scan of modules that glob each other ends");
    for k in 0..8 {
        let caller = format!("demo::app::p{k}::g{k}");
        assert!(
            edge_of(&facts, &caller, "demo::util::helper", EdgeKind::Calls).is_some(),
            "{caller} calls helper"
        );
        let callee = format!("demo::app::a{0}::f{0}", k % 5);
        assert!(
            edge_of(&facts, &caller, &callee, EdgeKind::Calls).is_some(),
            "{caller} calls {callee}"
        );
        assert_eq!(
            edge_of(&facts, &caller, "demo::util::new", EdgeKind::Calls),
            None
        );
    }
    assert!(edge_of(&facts, "demo::main", "demo::app::p0::g0", EdgeKind::Calls).is_some());
}

/// A coding agent's worktree inside the repository is the same code again:
/// it was indexed as a second copy (issue 36). A submodule is not.
#[test]
fn a_worktree_inside_the_repository_is_left_out_and_a_submodule_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "src/lib.rs", "");
    write(r, ".claude/skills/review.md", "text\n");
    // Git writes the path with forward slashes on every system.
    let git = r.join(".git").to_string_lossy().replace('\\', "/");
    write(r, ".git/worktrees/task/commondir", "../..\n");
    write(r, ".claude/worktrees/task/src/lib.rs", "");
    write(
        r,
        ".claude/worktrees/task/.git",
        &format!("gitdir: {git}/worktrees/task\n"),
    );
    // Its git directory was pruned; its folder stayed.
    write(r, "old/src/lib.rs", "");
    write(r, "old/.git", "gitdir: C:/gone/.git/worktrees/old\n");
    write(r, ".git/modules/worktrees/sub/HEAD", "");
    write(r, "worktrees/sub/src/lib.rs", "");
    write(
        r,
        "worktrees/sub/.git",
        "gitdir: ../../.git/modules/worktrees/sub\n",
    );

    assert_eq!(
        list_files(r).unwrap(),
        [
            ".claude/skills/review.md",
            "src/lib.rs",
            "worktrees/sub/src/lib.rs",
        ]
    );
    // The worktree itself, opened as a project, is listed.
    assert_eq!(
        list_files(&r.join(".claude/worktrees/task")).unwrap(),
        ["src/lib.rs"]
    );
}

/// A worktree is left out only where its code is read already.
#[test]
fn a_worktree_that_is_the_only_copy_of_its_code_stays_listed() {
    let link = |r: &Path, worktree: &str, git_dir: &Path| {
        let git_dir = git_dir.to_string_lossy().replace('\\', "/");
        write(
            r,
            &format!("{worktree}/.git"),
            &format!("gitdir: {git_dir}\n"),
        );
        write(r, &format!("{worktree}/lib.rs"), "");
    };
    // The repository is elsewhere: this folder has only its worktree.
    let elsewhere = tempfile::tempdir().unwrap();
    write(elsewhere.path(), "main/lib.rs", "");
    write(
        elsewhere.path(),
        "main/.git/worktrees/task/commondir",
        "../..\n",
    );
    let git_dir = elsewhere.path().join("main/.git/worktrees/task");
    let here = tempfile::tempdir().unwrap();
    link(here.path(), "task", &git_dir);
    assert_eq!(list_files(here.path()).unwrap(), ["task/lib.rs"]);

    // A folder that holds the main checkout too has the code twice.
    link(elsewhere.path(), "task", &git_dir);
    assert_eq!(list_files(elsewhere.path()).unwrap(), ["main/lib.rs"]);

    // The worktrees beside a bare repository, which has no checkout.
    let bare = tempfile::tempdir().unwrap();
    let b = bare.path();
    write(b, ".git", "gitdir: ./.bare\n");
    for name in ["main", "task"] {
        let git_dir = format!(".bare/worktrees/{name}");
        write(b, &format!("{git_dir}/commondir"), "../..\n");
        link(b, name, &b.join(&git_dir));
    }
    let listed = list_files(b).unwrap();
    for path in ["main/lib.rs", "task/lib.rs"] {
        assert!(listed.iter().any(|p| p == path), "{listed:?}");
    }

    // A worktree inside a worktree of the same repository.
    link(&b.join("main"), "inner", &b.join(".bare/worktrees/task"));
    assert_eq!(list_files(&b.join("main")).unwrap(), ["lib.rs"]);
}

/// `use … as _` brings a trait into scope and gives it no name. The `_` of
/// an inferred type is not that trait.
#[test]
fn a_trait_imported_without_a_name_is_not_what_an_inferred_type_names() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[package]\nname = \"demo\"\n");
    write(r, "src/lib.rs", "pub mod ext;\npub mod list;\n");
    write(
        r,
        "src/ext.rs",
        "pub trait Shout {\n    fn shout(&self) -> String;\n}\n",
    );
    write(
        r,
        "src/list.rs",
        "use crate::ext::Shout as _;\n\npub fn all(names: &[&str]) -> usize {\n    names.iter().collect::<Vec<_>>().len()\n}\n",
    );
    let facts = scan_repo(r).unwrap();
    let to_trait: Vec<_> = facts
        .edges
        .iter()
        .filter(|e| e.dst == "demo::ext::Shout")
        .collect();
    assert!(to_trait.is_empty(), "{to_trait:?}");
    // The import itself still joins the two files.
    assert!(facts.edges.iter().any(|e| {
        e.kind == EdgeKind::Imports && e.src == "file:src/list.rs" && e.dst == "file:src/ext.rs"
    }));
}
