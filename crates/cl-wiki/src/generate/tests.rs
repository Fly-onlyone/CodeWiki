use super::*;
use cw_vault::SourceRef;

#[test]
fn a_scan_without_a_hash_keeps_the_hash_a_writer_recorded() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("big.txt"), vec![b'x'; 2 * 1024 * 1024]).unwrap();
    let real = file_hash(dir.path(), "big.txt").unwrap();
    let mut sources = vec![SourceRef {
        path: "big.txt".into(),
        symbols: Vec::new(),
        hash: real.clone(),
    }];
    let scan: HashMap<&str, &str> = HashMap::from([("big.txt", "")]);
    assert!(changed_sources(dir.path(), &mut sources, &scan).is_empty());
    assert_eq!(sources[0].hash, real);
    // The file changes: the recorded hash still tells.
    std::fs::write(dir.path().join("big.txt"), vec![b'y'; 2 * 1024 * 1024]).unwrap();
    assert_eq!(
        changed_sources(dir.path(), &mut sources, &scan),
        ["big.txt changed"]
    );
}

#[test]
fn a_source_recorded_without_a_hash_holds_while_the_file_exists() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("big.txt"), vec![b'x'; 2 * 1024 * 1024]).unwrap();
    let mut sources = vec![
        SourceRef {
            path: "big.txt".into(),
            symbols: Vec::new(),
            hash: String::new(),
        },
        SourceRef {
            path: "gone.txt".into(),
            symbols: Vec::new(),
            hash: String::new(),
        },
    ];
    let behind = changed_sources(dir.path(), &mut sources, &HashMap::new());
    assert_eq!(behind, ["gone.txt is gone"]);
}

#[test]
fn the_breakdown_names_five_notes_a_rule_and_counts_the_rest() {
    let mut warned: BTreeMap<&'static str, (usize, Vec<String>)> = BTreeMap::new();
    warned.insert(
        "length",
        (9, (1..=7).map(|n| format!("01-Core/n{n}.md")).collect()),
    );
    warned.insert("mermaid-placement", (1, vec!["01-Core/m.md".to_string()]));
    let rules = lint_breakdown(warned);
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].rule, "length");
    assert_eq!(rules[0].count, 9);
    assert_eq!(rules[0].notes.len(), 5);
    assert_eq!(rules[0].notes[0], "01-Core/n1.md");
    assert_eq!(rules[0].more, 2);
    assert_eq!(rules[1].rule, "mermaid-placement");
    assert_eq!(rules[1].notes, ["01-Core/m.md"]);
    assert_eq!(rules[1].more, 0);
}
