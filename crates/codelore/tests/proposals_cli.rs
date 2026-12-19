//! `codelore approve`, `reject` and `update` on the proposal queue, also
//! under the review mode "approve everything".

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use cw_core::proposal_review::{self, Mode};

/// The folders the programs of a test keep their data in, in place of the
/// machine's: a program renames CodeWiki's folders when it starts.
const ROOTS: &str = concat!(
    env!("CARGO_TARGET_TMPDIR"),
    "/roots/",
    env!("CARGO_CRATE_NAME")
);

const NOTE: &str = "obsidian/01-Core/demo/Math Module.md";

/// Run the binary on the repository `repo` against its own data folder `data`.
fn codelore(repo: &Path, data: &Path, args: &[&str]) -> Output {
    // None of the machine's variables of CodeLore's, under either name.
    cw_core::env::remove_own_in(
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

/// A synced repository whose note its owner edited and whose source changed
/// since, so that the next update queues one proposal.
fn repository(data: &Path) -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    let r = repo.path();
    write(
        r,
        "Cargo.toml",
        "[package]\nname = \"demo\"\ndescription = \"Demo crate\"\n",
    );
    write(r, "src/lib.rs", "//! Demo crate.\npub mod math;\n");
    write(
        r,
        "src/math.rs",
        "//! Arithmetic helpers.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
    );
    stdout(&codelore(r, data, &["update"]));
    let note = fs::read_to_string(r.join(NOTE)).unwrap();
    write(r, NOTE, &format!("{note}\n## Gotchas\n\n- Mine.\n"));
    write(
        r,
        "src/math.rs",
        "//! Arithmetic helpers for the demo.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
    );
    repo
}

#[test]
fn an_update_queues_the_proposal_and_approve_applies_it() {
    let data = tempfile::tempdir().unwrap();
    let repo = repository(data.path());
    let r = repo.path();

    let text = stdout(&codelore(r, data.path(), &["update"]));
    assert!(!text.contains("Approved"), "{text}");
    let listed = stdout(&codelore(r, data.path(), &["proposals"]));
    let id = listed.split_whitespace().next().unwrap().to_string();
    assert!(listed.contains("Pending"), "{listed}");

    let text = stdout(&codelore(r, data.path(), &["approve", &id]));
    assert!(text.contains(&format!("applied {id}")), "{text}");
    let note = fs::read_to_string(r.join(NOTE)).unwrap();
    assert!(
        note.contains("for the demo") && note.contains("Mine."),
        "{note}"
    );
}

#[test]
fn reject_leaves_the_note_as_its_owner_wrote_it() {
    let data = tempfile::tempdir().unwrap();
    let repo = repository(data.path());
    let r = repo.path();
    stdout(&codelore(r, data.path(), &["update"]));
    let listed = stdout(&codelore(r, data.path(), &["proposals"]));
    let id = listed.split_whitespace().next().unwrap().to_string();

    let text = stdout(&codelore(r, data.path(), &["reject", &id]));
    assert!(text.contains(&format!("rejected {id}")), "{text}");
    let note = fs::read_to_string(r.join(NOTE)).unwrap();
    assert!(
        !note.contains("for the demo") && note.contains("Mine."),
        "{note}"
    );
}

#[test]
fn approve_everything_approves_what_an_update_queues() {
    let data = tempfile::tempdir().unwrap();
    let repo = repository(data.path());
    let r = repo.path();
    proposal_review::save_in(data.path(), Mode::ApproveAll).unwrap();

    let text = stdout(&codelore(r, data.path(), &["update"]));
    assert!(
        text.contains("Approved 1 proposals (approve everything is on)."),
        "{text}"
    );
    // What was applied does not count as waiting.
    assert!(text.contains("proposed: 0"), "{text}");
    let note = fs::read_to_string(r.join(NOTE)).unwrap();
    assert!(
        note.contains("for the demo") && note.contains("Mine."),
        "{note}"
    );
    let listed = stdout(&codelore(r, data.path(), &["proposals"]));
    assert!(
        listed.contains("Approved") && !listed.contains("Pending"),
        "{listed}"
    );
    let proposals = cw_vault::proposal::list(&r.join("obsidian")).unwrap();
    assert_eq!(
        proposals[0].decided_by.as_deref(),
        Some("approve everything")
    );
}

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=Ann", "-c", "user.email=dev@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git is installed");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

const OLD_SERVICE: &str = "06-Notes/Old Service.md";
const TEXT_ONLY: &str = "06-Notes/Text Only.md";

fn hand_note(title: &str, body: &str) -> String {
    format!("---\ntags: [notes]\n---\n\n# {title}\n\n> Mine.\n\n{body}\n")
}

/// A git repository with two notes their owner wrote about files under
/// `legacy/`, which are deleted and committed; one update has queued the
/// retire proposal for both notes.
fn repository_with_a_retire_proposal(data: &Path) -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    let r = repo.path();
    write(
        r,
        "Cargo.toml",
        "[package]\nname = \"demo\"\ndescription = \"Demo crate\"\n",
    );
    write(r, "src/lib.rs", "//! Demo crate.\npub fn run() {}\n");
    for file in ["service", "util"] {
        write(
            r,
            &format!("legacy/{file}.cfg"),
            &format!("# the {file} settings\nname = {file}\nmode = old\nretries = 3\n"),
        );
    }
    write(
        r,
        &format!("obsidian/{OLD_SERVICE}"),
        &hand_note("Old Service", "## Source\n\n- `legacy/service.cfg`"),
    );
    write(
        r,
        &format!("obsidian/{TEXT_ONLY}"),
        &hand_note("Text Only", "The helpers live in `legacy/util.cfg`."),
    );
    stdout(&codelore(r, data, &["update"]));
    git(r, &["init", "-q", "-b", "main"]);
    git(r, &["add", "-A"]);
    git(r, &["commit", "-q", "-m", "code and wiki"]);
    fs::remove_file(r.join("legacy/service.cfg")).unwrap();
    fs::remove_file(r.join("legacy/util.cfg")).unwrap();
    git(r, &["add", "-A"]);
    git(r, &["commit", "-q", "-m", "retire legacy"]);
    stdout(&codelore(r, data, &["update"]));
    repo
}

#[test]
fn approving_a_retire_proposal_deletes_its_notes_except_those_kept() {
    let data = tempfile::tempdir().unwrap();
    let repo = repository_with_a_retire_proposal(data.path());
    let r = repo.path();
    let vault = r.join("obsidian");
    let pending: Vec<_> = cw_vault::proposal::list(&vault)
        .unwrap()
        .into_iter()
        .filter(|p| p.kind == cw_vault::ProposalKind::Retire)
        .collect();
    assert_eq!(pending.len(), 1, "{pending:?}");
    let id = pending[0].id.clone();

    stdout(&codelore(
        r,
        data.path(),
        &["approve", &id, "--keep", TEXT_ONLY],
    ));
    assert!(
        !vault.join(OLD_SERVICE).exists(),
        "the note not kept is deleted"
    );
    assert!(vault.join(TEXT_ONLY).exists(), "the kept note stays");
    let done = cw_vault::proposal::get(&vault, &id).unwrap();
    assert_eq!(done.status, cw_vault::ProposalStatus::Approved);
}

#[test]
fn approve_says_in_its_help_what_a_retire_proposal_deletes() {
    let data = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    let help = stdout(&codelore(repo.path(), data.path(), &["approve", "--help"]));
    assert!(
        help.contains("--keep") && help.contains("deletes every note it lists, except"),
        "{help}"
    );
}
