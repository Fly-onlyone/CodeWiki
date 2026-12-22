//! `codelore search`: every kind of hit keeps its share of the places.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// The folders the programs of a test keep their data in, in place of the
/// machine's: a program renames CodeWiki's folders when it starts.
const ROOTS: &str = concat!(
    env!("CARGO_TARGET_TMPDIR"),
    "/roots/",
    env!("CARGO_CRATE_NAME")
);

/// Run the binary on the repository `repo` against its own data folder `data`.
fn codelore(repo: &Path, data: &Path, args: &[&str]) -> Output {
    // None of the machine's variables of CodeLore's, under either name.
    cl_core::env::remove_own_in(
        &mut Command::new(env!("CARGO_BIN_EXE_codelore")),
        Path::new(ROOTS),
    )
    .current_dir(repo)
    .args(args)
    .env("CODELORE_DATA_DIR", data)
    .output()
    .expect("the codelore binary runs")
}

fn stdout(output: &Output) -> String {
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A crate with far more symbols named for tests than notes about them.
fn repository() -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    let r = repo.path();
    write(
        r,
        "Cargo.toml",
        "[package]\nname = \"demo\"\ndescription = \"Demo crate\"\n",
    );
    write(r, "src/lib.rs", "//! Demo crate.\npub mod probes;\n");
    let mut probes = String::from("//! Probes of the demo crate.\n");
    for i in 0..40 {
        write!(probes, "\n/// Probe {i}.\npub fn test_{i:02}() {{}}\n").unwrap();
    }
    write(r, "src/probes.rs", &probes);
    write(
        r,
        "tests/probes.rs",
        "use demo::probes::test_00;\n\n#[test]\nfn runs() {\n    test_00();\n}\n",
    );
    repo
}

#[test]
fn a_search_lists_notes_beside_the_many_symbols_that_match() {
    let repo = repository();
    let data = tempfile::tempdir().unwrap();
    let (r, d) = (repo.path(), data.path());
    stdout(&codelore(r, d, &["update"]));

    let json = stdout(&codelore(
        r,
        d,
        &["--json", "search", "test", "--limit", "5"],
    ));
    let hits: serde_json::Value = serde_json::from_str(&json).unwrap();
    let hits = hits.as_array().unwrap();
    let of_kind = |kind: &str| hits.iter().filter(|hit| hit["kind"] == kind).count();
    assert!(
        hits.iter()
            .any(|hit| hit["key"] == "01-Core/demo/Tests of demo.md"),
        "{json}"
    );
    assert_eq!(of_kind("symbol"), 2, "{json}");

    // One kind asked for by name gets every place.
    let json = stdout(&codelore(
        r,
        d,
        &[
            "--json", "search", "test", "--kind", "symbol", "--limit", "5",
        ],
    ));
    let hits: serde_json::Value = serde_json::from_str(&json).unwrap();
    let hits = hits.as_array().unwrap();
    assert_eq!(hits.len(), 5, "{json}");
    assert!(hits.iter().all(|hit| hit["kind"] == "symbol"), "{json}");
}
