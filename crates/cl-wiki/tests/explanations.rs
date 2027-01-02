//! A coding agent explains notes: the queue, the brief and the submission.

use std::fs;
use std::path::Path;

use cl_illustrate::Picture;
use cl_parse::scan_repo;
use cl_vault::{NoteEntry, NoteKind, ProposalKind, ProposalStatus, VaultMeta, proposal};
use cl_wiki::explanations::{
    self, Brief, Counts, DEFAULT_LIMIT, MAX_SECTION_WORDS, Outcome, Scope, Submission, Why, Written,
};
use cl_wiki::{Report, analyze, generate};

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    fs::read_to_string(root.join(rel)).unwrap()
}

/// A workspace of two crates, synced once.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(
        r,
        "crates/engine/Cargo.toml",
        "[package]\nname = \"engine\"\ndescription = \"Order matching engine\"\n",
    );
    write(
        r,
        "crates/engine/src/lib.rs",
        "//! Order matching engine.\npub mod book;\npub mod pricing;\n",
    );
    write(
        r,
        "crates/engine/src/book.rs",
        "//! The order book. Orders rest here until matched.\nuse crate::pricing::Price;\n\n/// Holds resting orders, best price first.\npub struct OrderBook { best: Price }\n\nimpl OrderBook {\n    /// Create an empty book.\n    pub fn new() -> Self { Self { best: Price::zero() } }\n    /// Insert an order at `price`.\n    pub fn insert(&mut self, price: Price) { self.best = price; }\n    /// Best resting price.\n    pub fn best(&self) -> Price { self.best }\n}\n",
    );
    write(
        r,
        "crates/engine/src/pricing.rs",
        "//! Price arithmetic.\n\n/// A price in integer ticks.\n#[derive(Clone, Copy)]\npub struct Price(pub u64);\n\nimpl Price {\n    /// The zero price.\n    pub fn zero() -> Self { Price(0) }\n}\n",
    );
    write(
        r,
        "crates/cli/Cargo.toml",
        "[package]\nname = \"cli\"\n[dependencies]\nengine = { path = \"../engine\" }\n",
    );
    write(
        r,
        "crates/cli/src/main.rs",
        "use engine::book::OrderBook;\nuse engine::pricing::Price;\n\nfn main() {\n    let mut book = OrderBook::new();\n    book.insert(Price::zero());\n    let _ = book.best();\n}\n",
    );
    sync(r);
    dir
}

fn sync(root: &Path) -> Report {
    let facts = scan_repo(root).unwrap();
    generate(root, &facts, &analyze(&facts), None).unwrap()
}

fn entry(root: &Path, note: &str) -> NoteEntry {
    VaultMeta::load(&root.join("obsidian"))
        .unwrap()
        .by_path(note)
        .unwrap()
        .clone()
}

const PRICE: &str = "01-Core/engine/Price.md";
const PRICE_PICTURES: &str = "01-Core/engine/Price.openui";
const BOOK: &str = "01-Core/engine/OrderBook.md";
const FLOW: &str = "00-Architecture/Crate Dependency Flow.md";
const WORKS: &str = "A price counts ticks. One tick is the smallest step a price can move, so two prices compare as two whole numbers and no rounding is needed.";
const GOTCHA: &str = "- A price is never negative: the type holds an unsigned number.";
const FLOW_PICTURE: &str = "root = Picture([f])\nf = Flow([Step(\"A number of ticks\"), Step(\"One price\", \"Compared as a whole number.\")])\n";
const CALLOUT: &str = "root = Picture([c])\nc = Callout(\"Never negative.\", \"warning\")\n";

fn written(heading: &str, text: &str) -> Written {
    Written {
        heading: heading.into(),
        text: text.into(),
    }
}

fn picture(section: &str, source: &str) -> Picture {
    Picture {
        section: section.into(),
        source: source.into(),
    }
}

/// A submission for `note`, written from its brief as it is now.
fn submission(root: &Path, note: &str, sections: &[(&str, &str)]) -> Submission {
    Submission {
        base: explanations::brief(root, note).unwrap().base,
        sections: sections.iter().map(|(h, t)| written(h, t)).collect(),
        model: Some("test-agent".into()),
        ..Submission::default()
    }
}

fn submit(root: &Path, note: &str, submission: &Submission) -> Outcome {
    explanations::submit(root, note, submission).unwrap()
}

/// Explain the note about `Price`, with a picture in each of two sections.
fn explain_price(root: &Path) -> Outcome {
    let mut sent = submission(root, PRICE, &[("How it works", WORKS), ("Gotchas", GOTCHA)]);
    sent.pictures = vec![
        picture("Gotchas", CALLOUT),
        picture("How it works", FLOW_PICTURE),
    ];
    submit(root, PRICE, &sent)
}

fn issues(outcome: Outcome) -> Vec<String> {
    match outcome {
        Outcome::Issues { issues } => issues,
        other => panic!("expected issues, got {other:?}"),
    }
}

#[path = "explanations/crlf_and_pictures.rs"]
mod crlf_and_pictures;
#[path = "explanations/opening.rs"]
mod opening;
#[path = "explanations/queue.rs"]
mod queue;
#[path = "explanations/submit.rs"]
mod submit;
#[path = "explanations/tests_section.rs"]
mod tests_section;
