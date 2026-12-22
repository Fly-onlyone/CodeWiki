use super::*;
use cl_embed::LocalEmbedder;

fn doc(key: &str, title: &str, body: &str) -> Document {
    Document {
        kind: "note".into(),
        key: key.into(),
        title: title.into(),
        body: body.into(),
    }
}

fn corpus() -> Vec<Document> {
    vec![
        doc(
            "resolver.md",
            "Name Resolver",
            "Resolves paths written in source to the symbols they name.",
        ),
        doc(
            "auth.md",
            "Token Middleware",
            "Rejects requests whose bearer token does not match.",
        ),
        doc(
            "layout.md",
            "Graph Layout",
            "Places nodes with a force simulation.",
        ),
    ]
}

fn indexed() -> Index {
    let mut index = Index::open_in_memory().unwrap();
    index.replace_documents(&["note"], &corpus()).unwrap();
    let embedded =
        embed_documents(&mut index, &LocalEmbedder::default(), &["note"], &corpus()).unwrap();
    assert_eq!(embedded, 3);
    index
}

#[test]
fn embeds_only_new_and_changed_documents() {
    let mut index = indexed();
    let embedder = LocalEmbedder::default();
    assert_eq!(
        embed_documents(&mut index, &embedder, &["note"], &corpus()).unwrap(),
        0
    );
    let mut changed = corpus();
    changed[0].body.push_str(" Follows re-exports.");
    changed.pop();
    assert_eq!(
        embed_documents(&mut index, &embedder, &["note"], &changed).unwrap(),
        1
    );
    // The removed document's vector is gone.
    assert_eq!(index.vector_hashes(&["note"]).unwrap().len(), 2);
    // Another embedder re-embeds everything.
    let other = LocalEmbedder { dimensions: 64 };
    assert_eq!(
        embed_documents(&mut index, &other, &["note"], &changed).unwrap(),
        2
    );
}

#[test]
fn one_document_is_embedded_beside_the_others_of_its_embedder_only() {
    let mut index = indexed();
    let embedder = LocalEmbedder::default();
    let before = index.vector_hashes(&["note"]).unwrap();
    let mut changed = corpus();
    changed[0].body.push_str(" Follows re-exports.");
    embed_one(&mut index, &embedder, &changed[0]).unwrap();
    let after = index.vector_hashes(&["note"]).unwrap();
    assert_eq!(after.len(), 3);
    let moved = after.iter().filter(|(id, hash)| before[*id] != **hash);
    assert_eq!(moved.count(), 1);
    assert!(!behind(&index, &embedder.name(), &["note"]).unwrap());
    // The next whole run finds nothing left to do: the hash is the same.
    assert_eq!(
        embed_documents(&mut index, &embedder, &["note"], &changed).unwrap(),
        0
    );

    // Another embedder's vector never joins them; the kind waits.
    let other = LocalEmbedder { dimensions: 64 };
    embed_one(&mut index, &other, &corpus()[0]).unwrap();
    assert_eq!(index.vector_hashes(&["note"]).unwrap(), after);
    assert!(behind(&index, &embedder.name(), &["note"]).unwrap());
}

#[test]
fn a_document_the_embedder_failed_on_is_embedded_with_the_next_one() {
    let mut index = indexed();
    let embedder = LocalEmbedder::default();
    let mut changed = corpus();
    changed[0].body.push_str(" Follows re-exports.");
    changed[1].body.push_str(" Answers 401.");
    index.replace_documents(&["note"], &changed).unwrap();
    // What `refresh_one` leaves of the first one when the embedder fails.
    index.set_meta(&format!("{WAITING}note"), "1").unwrap();

    embed_one(&mut index, &embedder, &changed[1]).unwrap();
    assert!(!behind(&index, &embedder.name(), &["note"]).unwrap());
    assert_eq!(
        embed_documents(&mut index, &embedder, &["note"], &changed).unwrap(),
        0
    );
}

#[test]
fn vectors_find_word_forms_full_text_misses() {
    let index = indexed();
    // No document contains the word "resolving"; prefix matching on the
    // whole word finds nothing.
    assert!(index.search("resolving", None, 5).unwrap().is_empty());
    let embedder = LocalEmbedder::default();
    let hits = search_with(&index, Some(&embedder), "resolving", None, 5).unwrap();
    assert_eq!(hits.first().map(|h| h.key.as_str()), Some("resolver.md"));
    assert!(hits[0].snippet.starts_with("Resolves paths"));
    // Without an embedder the result is exactly full-text search.
    assert!(
        search_with(&index, None, "resolving", None, 5)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_match_on_both_sides_ranks_first() {
    let index = indexed();
    let embedder = LocalEmbedder::default();
    let hits = search_with(&index, Some(&embedder), "bearer token", None, 5).unwrap();
    assert_eq!(hits[0].key, "auth.md");
    assert!(hits.iter().all(|h| h.kind == "note"));
    // Unrelated documents stay out: nothing here is about tokens.
    assert!(hits.iter().all(|h| h.key != "layout.md"));
    assert!(
        search_with(&index, Some(&embedder), "bearer token", Some("symbol"), 5)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_note_titled_like_the_query_stays_above_vector_matches() {
    let mut index = Index::open_in_memory().unwrap();
    let docs = vec![
        doc(
            "05/CI Workflow (docker.yml).md",
            "CI Workflow (docker.yml)",
            "ci workflow docker yml ci workflow docker yml ci workflow",
        ),
        doc(
            "05/CI Workflow (ci.yml).md",
            "CI Workflow (ci.yml)",
            "Runs cargo fmt and clippy on every push.",
        ),
        doc(
            "05/Pipelines.md",
            "Pipelines",
            "ci workflow ci yml ci workflow ci yml ci workflow ci yml",
        ),
    ];
    index.replace_documents(&["note"], &docs).unwrap();
    let embedder = LocalEmbedder::default();
    embed_documents(&mut index, &embedder, &["note"], &docs).unwrap();
    for query in ["CI Workflow (ci.yml)", "ci workflow ci yml"] {
        let hits = search_with(&index, Some(&embedder), query, None, 5).unwrap();
        let keys: Vec<&str> = hits.iter().map(|h| h.key.as_str()).collect();
        let wanted = "05/CI Workflow (ci.yml).md";
        if query == "CI Workflow (ci.yml)" {
            assert_eq!(keys[0], wanted, "{keys:?}");
        }
        assert_eq!(keys.iter().filter(|k| **k == wanted).count(), 1, "{keys:?}");
    }
}

/// The local embedder under another name: same vectors, same length, but
/// to the index a different embedder.
struct Renamed(LocalEmbedder);

impl Embedder for Renamed {
    fn name(&self) -> String {
        "renamed".into()
    }

    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        self.0.embed(texts)
    }
}

#[test]
fn vectors_of_an_earlier_embedder_are_not_compared() {
    let mut index = indexed();
    let other = Renamed(LocalEmbedder::default());
    // Its vectors would have the right length, so only the recorded name
    // keeps them apart: the search is full-text alone.
    assert!(
        search_with(&index, Some(&other), "resolving", None, 5)
            .unwrap()
            .is_empty()
    );
    assert!(
        search_with(&index, Some(&other), "resolving", Some("note"), 5)
            .unwrap()
            .is_empty()
    );
    // The next update embeds everything again, and they count.
    assert_eq!(
        embed_documents(&mut index, &other, &["note"], &corpus()).unwrap(),
        3
    );
    let hits = search_with(&index, Some(&other), "resolving", None, 5).unwrap();
    assert_eq!(hits.first().map(|h| h.key.as_str()), Some("resolver.md"));
    // The embedder used before is now the stranger.
    let first = LocalEmbedder::default();
    assert!(
        search_with(&index, Some(&first), "resolving", None, 5)
            .unwrap()
            .is_empty()
    );
}

/// An embedder that takes one document at a time, as a slow model does.
struct OneByOne(LocalEmbedder);

impl Embedder for OneByOne {
    fn name(&self) -> String {
        "one-by-one".into()
    }

    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        assert!(texts.len() <= 1, "more than its batch size");
        self.0.embed(texts)
    }

    fn batch_size(&self) -> usize {
        1
    }
}

fn stop_after(batches: usize) -> impl FnMut(Progress) -> ControlFlow<()> {
    let mut seen = 0;
    move |_| {
        seen += 1;
        if seen >= batches {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}

#[test]
fn a_run_that_is_stopped_goes_on_where_it_stopped() {
    let mut index = Index::open_in_memory().unwrap();
    index.replace_documents(&["note"], &corpus()).unwrap();
    let embedder = OneByOne(LocalEmbedder::default());
    let mut seen = Vec::new();
    let mut on_batch = |progress: Progress| {
        seen.push(progress);
        ControlFlow::Break(())
    };
    let first =
        embed_documents_with(&mut index, &embedder, &["note"], &corpus(), &mut on_batch).unwrap();
    assert_eq!(first, Progress { done: 1, total: 3 });
    assert_eq!(seen, [Progress { done: 1, total: 3 }]);
    // The one batch is stored, and the index knows that more wait.
    assert_eq!(index.vector_hashes(&["note"]).unwrap().len(), 1);
    assert!(behind(&index, &embedder.name(), &["note"]).unwrap());

    // The next run embeds the other two and no more.
    let second = embed_documents_with(
        &mut index,
        &embedder,
        &["note"],
        &corpus(),
        &mut stop_after(usize::MAX),
    )
    .unwrap();
    assert_eq!(second, Progress { done: 2, total: 2 });
    assert_eq!(index.vector_hashes(&["note"]).unwrap().len(), 3);
    assert!(!behind(&index, &embedder.name(), &["note"]).unwrap());
    let hits = search_with(&index, Some(&embedder), "resolving", None, 5).unwrap();
    assert_eq!(hits.first().map(|h| h.key.as_str()), Some("resolver.md"));
}

#[test]
fn a_stopped_switch_of_embedder_never_counts_as_current() {
    let mut index = indexed();
    let first = LocalEmbedder::default();
    let other = OneByOne(LocalEmbedder::default());
    embed_documents_with(&mut index, &other, &["note"], &corpus(), &mut stop_after(1)).unwrap();
    // One vector is the other embedder's, two are the first one's. To
    // neither embedder is that mix its own: both search by words alone.
    for embedder in [&first as &dyn Embedder, &other] {
        assert!(
            search_with(&index, Some(embedder), "resolving", None, 5)
                .unwrap()
                .is_empty()
        );
        assert!(behind(&index, &embedder.name(), &["note"]).unwrap());
    }
    // Back to the first embedder: only the replaced vector is made again.
    assert_eq!(
        embed_documents(&mut index, &first, &["note"], &corpus()).unwrap(),
        1
    );
    assert!(!behind(&index, &first.name(), &["note"]).unwrap());
    let hits = search_with(&index, Some(&first), "resolving", None, 5).unwrap();
    assert_eq!(hits.first().map(|h| h.key.as_str()), Some("resolver.md"));
}

#[test]
fn an_update_with_the_same_embedder_keeps_the_search_working_meanwhile() {
    let mut index = indexed();
    let embedder = LocalEmbedder::default();
    let mut changed = corpus();
    changed[1]
        .body
        .push_str(" Tokens are compared in constant time.");
    changed[2].body.push_str(" Barnes-Hut keeps it fast.");
    // Planned and not carried out, as when an update stops early.
    let run = Run::plan(&mut index, &embedder, &["note"], &changed).unwrap();
    assert_eq!(run.progress(), Progress { done: 0, total: 2 });
    assert!(behind(&index, &embedder.name(), &["note"]).unwrap());
    // Every stored vector is still this embedder's, so they are compared.
    let hits = search_with(&index, Some(&embedder), "resolving", None, 5).unwrap();
    assert_eq!(hits.first().map(|h| h.key.as_str()), Some("resolver.md"));
}

#[test]
fn a_budget_that_ran_out_leaves_the_rest_waiting() {
    let mut index = Index::open_in_memory().unwrap();
    index.replace_documents(&["note"], &corpus()).unwrap();
    let embedder = OneByOne(LocalEmbedder::default());
    // No time at all still embeds one batch, so that every update gets
    // somewhere.
    let none = Some(Duration::ZERO);
    let progress = embed_within(&mut index, &embedder, &["note"], &corpus(), none).unwrap();
    assert_eq!(progress, Progress { done: 1, total: 3 });
    assert!(behind(&index, &embedder.name(), &["note"]).unwrap());
    // Time enough embeds the rest, as no limit does.
    let plenty = Some(Duration::from_secs(60));
    let progress = embed_within(&mut index, &embedder, &["note"], &corpus(), plenty).unwrap();
    assert_eq!(progress, Progress { done: 2, total: 2 });
    assert!(!behind(&index, &embedder.name(), &["note"]).unwrap());
    let progress = embed_within(&mut index, &embedder, &["note"], &corpus(), None).unwrap();
    assert_eq!(progress, Progress { done: 0, total: 0 });
}

#[test]
fn a_run_refuses_vectors_that_do_not_match_its_batch() {
    let mut index = Index::open_in_memory().unwrap();
    index.replace_documents(&["note"], &corpus()).unwrap();
    let embedder = LocalEmbedder::default();
    let mut run = Run::plan(&mut index, &embedder, &["note"], &corpus()).unwrap();
    assert_eq!(run.next().len(), 3);
    let error = run.store(&mut index, vec![vec![1.0]]).unwrap_err();
    assert!(
        error.to_string().contains("1 vectors for 3 texts"),
        "{error}"
    );
    assert!(!run.is_done());
}

/// An embedder whose query vector is not the vector of the query's text,
/// as with a model that puts an instruction before a query.
struct Instructed(LocalEmbedder);

impl Embedder for Instructed {
    fn name(&self) -> String {
        self.0.name()
    }

    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        self.0.embed(texts)
    }

    fn embed_query(&self, _text: &str) -> Result<Vec<f32>> {
        Ok(self.0.embed_one("token middleware bearer"))
    }
}

#[test]
fn a_search_embeds_its_text_as_a_query() {
    let index = indexed();
    let embedder = Instructed(LocalEmbedder::default());
    // No document holds this word; only the query vector can find one.
    let hits = search_with(&index, Some(&embedder), "zzz", None, 5).unwrap();
    assert_eq!(hits.first().map(|h| h.key.as_str()), Some("auth.md"));
}

#[test]
fn an_index_from_before_the_embedder_was_recorded_still_matches() {
    let mut index = Index::open_in_memory().unwrap();
    index.replace_documents(&["note"], &corpus()).unwrap();
    let embedder = LocalEmbedder::default();
    let texts: Vec<String> = corpus().iter().map(text_of).collect();
    let rows: Vec<VectorRow> = corpus()
        .iter()
        .zip(embedder.embed(&texts).unwrap())
        .map(|(document, vector)| VectorRow {
            kind: document.kind.clone(),
            key: document.key.clone(),
            title: document.title.clone(),
            hash: "old".into(),
            vector,
        })
        .collect();
    let keep = rows
        .iter()
        .map(|row| (row.kind.clone(), row.key.clone()))
        .collect();
    // Stored the way an older version did: no embedder is recorded.
    index.store_vectors(&["note"], &keep, &rows).unwrap();
    let hits = search_with(&index, Some(&embedder), "resolving", None, 5).unwrap();
    assert_eq!(hits.first().map(|h| h.key.as_str()), Some("resolver.md"));
}

#[test]
fn the_slot_takes_another_embedder_while_the_old_one_is_in_use() {
    use cl_core::settings::{EMBED_PROVIDER, Settings};

    let resolved = |provider: &str| {
        let mut saved = Settings::default();
        saved.set(EMBED_PROVIDER, provider).unwrap();
        Resolved::from_parts(&saved, |_| None)
    };
    let slot = Slot::new();
    slot.configure(&resolved("local"));
    let held = slot.get().expect("the local embedder");
    assert_eq!(held.name(), LocalEmbedder::default().name());

    slot.configure(&resolved("none"));
    assert!(slot.get().is_none());
    // Work that took the embedder before the change finishes with it.
    assert_eq!(held.embed(&["still here".to_string()]).unwrap().len(), 1);

    // A setting that cannot be used turns semantic search off.
    slot.configure(&resolved("no-such-embedder"));
    assert!(slot.get().is_none());
    slot.configure(&resolved("local"));
    assert!(slot.get().is_some());
}

fn of_kind(kind: &str, key: &str, title: &str, body: &str) -> Document {
    Document {
        kind: kind.into(),
        key: key.into(),
        title: title.into(),
        body: body.into(),
    }
}

/// A note as long as a real one: many times the text of a symbol.
fn long_note(key: &str, title: &str) -> Document {
    let body = format!(
        "How the tests of the repository run. {}",
        "It covers parsing, indexing and rendering of the wiki. ".repeat(60)
    );
    of_kind("note", key, title, &body)
}

/// A repository whose symbols crowd its notes out of a pool the kinds
/// share: 40 short symbols named for tests, `notes` long notes about
/// tests and `files` test files.
fn crowded(notes: usize, files: usize) -> Vec<Document> {
    let titles = [
        "Testing",
        "Tests of demo",
        "Test Notes",
        "Test Map",
        "Tests of core",
    ];
    let mut docs: Vec<Document> = (0..40)
        .map(|i| {
            of_kind(
                "symbol",
                &format!("demo::tests::test_{i:02}"),
                &format!("test_{i:02}"),
                &format!("demo::tests::test_{i:02}\nfn test_{i:02}()\n"),
            )
        })
        .collect();
    docs.extend(
        titles
            .iter()
            .take(notes)
            .map(|title| long_note(&format!("01/{title}.md"), title)),
    );
    docs.extend((0..files).map(|i| {
        of_kind(
            "file",
            &format!("crates/demo/tests/test_{i}.rs"),
            &format!("test_{i}.rs"),
            &format!("crates demo tests test_{i} rs"),
        )
    }));
    docs
}

const KINDS_STORED: [&str; 3] = ["note", "symbol", "file"];

/// An index of `docs`, with their vectors when `embedded`.
fn index_of(docs: &[Document], embedded: bool) -> Index {
    let mut index = Index::open_in_memory().unwrap();
    index.replace_documents(&KINDS_STORED, docs).unwrap();
    if embedded {
        embed_documents(&mut index, &LocalEmbedder::default(), &KINDS_STORED, docs).unwrap();
    }
    index
}

/// How many notes, symbols and files `hits` holds.
fn kinds_of(hits: &[Hit]) -> [usize; 3] {
    KINDS_STORED.map(|kind| hits.iter().filter(|hit| hit.kind == kind).count())
}

/// A search of `index` over all kinds, by words alone or with vectors.
fn all_kinds(index: &Index, embedded: bool, text: &str, limit: usize) -> Vec<Hit> {
    let embedder = LocalEmbedder::default();
    let embedder = embedded.then_some(&embedder as &dyn Embedder);
    search_with(index, embedder, text, None, limit).unwrap()
}

#[test]
fn each_kind_keeps_its_share_of_the_places() {
    for embedded in [false, true] {
        let index = index_of(&crowded(5, 3), embedded);
        // Of every five places, two for notes, two for symbols, one for
        // files, however many symbols match.
        let hits = all_kinds(&index, embedded, "test", 10);
        assert_eq!(kinds_of(&hits), [4, 4, 2], "embedded: {embedded}");
        let hits = all_kinds(&index, embedded, "test", 5);
        assert_eq!(kinds_of(&hits), [2, 2, 1], "embedded: {embedded}");
    }
}

#[test]
fn a_kind_that_runs_out_gives_its_places_away() {
    for embedded in [false, true] {
        let no_files = index_of(&crowded(5, 0), embedded);
        let hits = all_kinds(&no_files, embedded, "test", 10);
        assert_eq!(kinds_of(&hits), [5, 5, 0], "embedded: {embedded}");

        let one_note = index_of(&crowded(1, 0), embedded);
        let hits = all_kinds(&one_note, embedded, "test", 10);
        assert_eq!(kinds_of(&hits), [1, 9, 0], "embedded: {embedded}");
    }
}

#[test]
fn hits_named_like_the_query_stay_above_the_shared_places() {
    let mut docs = crowded(5, 3);
    docs.push(of_kind(
        "symbol",
        "demo::test",
        "test",
        "demo::test\nfn test()\n",
    ));
    docs.push(long_note("01/Test.md", "Test"));
    for embedded in [false, true] {
        let index = index_of(&docs, embedded);
        let hits = all_kinds(&index, embedded, "test", 12);
        let keys: Vec<&str> = hits.iter().map(|hit| hit.key.as_str()).collect();
        assert_eq!(keys[..2], ["01/Test.md", "demo::test"], "{keys:?}");
        assert_eq!(kinds_of(&hits[2..]), [4, 4, 2], "{keys:?}");
    }
}

#[test]
fn a_search_of_one_kind_is_not_shared() {
    let index = index_of(&crowded(5, 3), false);
    let hits = search_with(&index, None, "test", Some("symbol"), 10).unwrap();
    assert_eq!(kinds_of(&hits), [0, 10, 0]);
    let keys = |hits: &[Hit]| -> Vec<String> { hits.iter().map(|h| h.key.clone()).collect() };
    assert_eq!(
        keys(&hits),
        keys(&index.search("test", Some("symbol"), 10).unwrap())
    );
}

/// The local embedder, counting the queries it is asked to embed.
struct Counting {
    inner: LocalEmbedder,
    name: Option<&'static str>,
    queries: std::sync::atomic::AtomicUsize,
}

impl Counting {
    fn named(name: Option<&'static str>) -> Self {
        Self {
            inner: LocalEmbedder::default(),
            name,
            queries: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    fn queries(&self) -> usize {
        self.queries.load(Ordering::Relaxed)
    }
}

impl Embedder for Counting {
    fn name(&self) -> String {
        self.name.map_or_else(|| self.inner.name(), str::to_string)
    }

    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        self.inner.embed(texts)
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        self.queries.fetch_add(1, Ordering::Relaxed);
        Ok(self.inner.embed_one(text))
    }
}

#[test]
fn a_search_over_all_kinds_embeds_its_text_once() {
    let index = index_of(&crowded(5, 3), true);
    let embedder = Counting::named(None);
    let hits = search_with(&index, Some(&embedder), "test", None, 10).unwrap();
    assert_eq!(kinds_of(&hits), [4, 4, 2]);
    assert_eq!(embedder.queries(), 1);
    // An embedder that made none of the stored vectors is asked nothing.
    let stranger = Counting::named(Some("stranger"));
    search_with(&index, Some(&stranger), "test", None, 10).unwrap();
    assert_eq!(stranger.queries(), 0);
}
