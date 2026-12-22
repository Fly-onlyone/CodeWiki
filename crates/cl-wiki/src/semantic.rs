//! Semantic search: embeds search documents and blends vector matches with
//! full-text matches.
//!
//! Full-text search finds the words typed. Vectors also find documents that
//! use other forms of those words, or (with a neural embedder) other words
//! for the same idea. Results of both are merged by rank, so neither side's
//! score scale matters. Notes, symbols and files are ranked apart and share
//! the places of a result, so the many short symbols do not hide the notes.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use cl_core::settings::Resolved;
use cl_core::{Result, sha256_hex};
use cl_embed::Embedder;
use cl_index::{Document, Hit, Index, VectorRow};

/// Vector matches below this similarity are noise, not relatives.
const MIN_SIMILARITY: f64 = 0.18;
/// Rank damping of reciprocal rank fusion; the usual value.
const RRF_K: f64 = 60.0;
/// Characters of a document's opening shown when full-text search gave no snippet.
const OPENING_CHARS: usize = 160;
/// The kinds of search document, in the order a search of all of them asks.
const KINDS: [&str; 3] = ["note", "symbol", "file"];
/// Whose turn each place of a search of all kinds is: of every five places,
/// two go to notes, two to symbols and one to files.
const ROUND: [&str; 5] = ["note", "symbol", "note", "symbol", "file"];
/// Start of the index's meta key that names the embedder which made the
/// vectors of one kind of document.
const MADE_BY: &str = "vectors_embedder:";
/// What that key holds while a run replaces another embedder's vectors. No
/// embedder has this name, so the vectors are compared with no query.
const MIXED: &str = "(being replaced)";
/// Start of the meta key that says whether documents of one kind wait for
/// their vector: "1" from the plan of a run until the run is done.
const WAITING: &str = "vectors_waiting:";

/// An embedder, or the fact that semantic search is off. A bad setting is
/// reported once and turns semantic search off rather than failing every
/// index update.
fn built(embedder: Result<Option<Box<dyn Embedder>>>) -> Option<Arc<dyn Embedder>> {
    match embedder {
        Ok(embedder) => embedder.map(Arc::from),
        Err(error) => {
            log::warn!("semantic search is off: {error}");
            None
        }
    }
}

/// The place that holds the embedder in use. It can be given another one
/// while the program runs; work that already took the old one finishes with
/// it.
pub struct Slot {
    /// `None` until something asks: nothing has been chosen yet.
    current: RwLock<Option<Option<Arc<dyn Embedder>>>>,
}

impl Slot {
    pub const fn new() -> Self {
        Self {
            current: RwLock::new(None),
        }
    }

    /// The embedder in use. Before [`Slot::configure`] is called it is the
    /// one the environment alone names, so a program that never reads the
    /// settings file (a test, above all) is not changed by one.
    pub fn get(&self) -> Option<Arc<dyn Embedder>> {
        if let Some(chosen) = &*self.current.read().unwrap_or_else(|p| p.into_inner()) {
            return chosen.clone();
        }
        let mut current = self.current.write().unwrap_or_else(|p| p.into_inner());
        current
            .get_or_insert_with(|| built(cl_embed::from_env()))
            .clone()
    }

    /// Use the embedder the settings in effect name, from now on.
    pub fn configure(&self, resolved: &Resolved) {
        let embedder = built(cl_embed::from_settings(resolved));
        *self.current.write().unwrap_or_else(|p| p.into_inner()) = Some(embedder);
    }
}

impl Default for Slot {
    fn default() -> Self {
        Self::new()
    }
}

static EMBEDDER: Slot = Slot::new();

/// The embedder this process uses; `None` when semantic search is off.
pub fn embedder() -> Option<Arc<dyn Embedder>> {
    EMBEDDER.get()
}

/// Use the embedder the settings in effect name. The programs call this at
/// their start, and the backend again when the settings change, so no restart
/// is needed.
pub fn configure(resolved: &Resolved) {
    EMBEDDER.configure(resolved);
}

fn text_of(document: &Document) -> String {
    format!("{}\n{}", document.title, document.body)
}

/// The hash a vector carries: of the text and of the embedder it came from.
fn hash_of(model: &str, text: &str) -> String {
    sha256_hex(format!("{model}\n{text}").as_bytes())
}

/// Whether the vectors of `kind` can be compared with a query that the
/// embedder `name` made. Vectors of an embedder chosen earlier stay in the
/// index until the next update; compared with another embedder's query they
/// would give scores that mean nothing. An index written before the embedder
/// was recorded counts as current.
fn made_by(index: &Index, kind: &str, name: &str) -> bool {
    match index.meta(&format!("{MADE_BY}{kind}")) {
        Ok(Some(recorded)) => recorded == name,
        _ => true,
    }
}

/// Whether documents of `kinds` still wait for a vector of the embedder
/// `name`: another embedder made the stored ones, or a run was cut short.
/// The backend embeds such an index in the background.
pub fn behind(index: &Index, name: &str, kinds: &[&str]) -> Result<bool> {
    for kind in kinds {
        let made_by = index.meta(&format!("{MADE_BY}{kind}"))?;
        let waiting = index.meta(&format!("{WAITING}{kind}"))?;
        if made_by.as_deref() != Some(name) || waiting.as_deref() == Some("1") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// How far a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Documents embedded and stored by this run.
    pub done: usize,
    /// Documents this run set out to embed.
    pub total: usize,
}

struct Pending {
    kind: String,
    key: String,
    title: String,
    text: String,
    hash: String,
}

/// One pass that brings the stored vectors of some kinds in line with their
/// documents, a batch at a time.
///
/// A neural model takes minutes over a repository. A run stores every batch,
/// so one that is stopped keeps what it did and the next run goes on from
/// there: a document whose vector is stored is not embedded again. The caller
/// drives it, which lets a server embed without holding a lock and take the
/// lock for [`Run::store`] alone:
///
/// ```text
/// let mut run = Run::plan(index, embedder, kinds, documents)?;
/// while !run.is_done() {
///     let vectors = embedder.embed(&run.next())?;
///     run.store(index, vectors)?;
/// }
/// run.finish(index)?;
/// ```
pub struct Run {
    model: String,
    kinds: Vec<String>,
    pending: Vec<Pending>,
    done: usize,
    batch: usize,
}

impl Run {
    /// Compare the stored vectors with `documents`, drop the vectors of
    /// removed documents, and note which documents must be embedded.
    pub fn plan(
        index: &mut Index,
        embedder: &dyn Embedder,
        kinds: &[&str],
        documents: &[Document],
    ) -> Result<Self> {
        let model = embedder.name();
        let stored = index.vector_hashes(kinds)?;
        let mut keep = HashSet::new();
        let mut pending = Vec::new();
        for document in documents {
            let id = (document.kind.clone(), document.key.clone());
            let text = text_of(document);
            let hash = hash_of(&model, &text);
            if stored.get(&id) != Some(&hash) {
                pending.push(Pending {
                    kind: document.kind.clone(),
                    key: document.key.clone(),
                    title: document.title.clone(),
                    text,
                    hash,
                });
            }
            keep.insert(id);
        }
        index.prune_vectors(kinds, &keep)?;
        for kind in kinds {
            let waits = pending.iter().any(|document| document.kind == *kind);
            index.set_meta(&format!("{WAITING}{kind}"), if waits { "1" } else { "0" })?;
            // Until the run is done, the vectors of a kind that another
            // embedder made are a mix of two embedders. Record that, so that
            // a run cut short does not leave the other embedder's name, which
            // would make the mix count as current after a switch back to it.
            let key = format!("{MADE_BY}{kind}");
            if waits && index.meta(&key)?.is_some_and(|recorded| recorded != model) {
                index.set_meta(&key, MIXED)?;
            }
        }
        Ok(Self {
            batch: embedder.batch_size().max(1),
            model,
            kinds: kinds.iter().map(|kind| kind.to_string()).collect(),
            pending,
            done: 0,
        })
    }

    pub fn progress(&self) -> Progress {
        Progress {
            done: self.done,
            total: self.pending.len(),
        }
    }

    /// Whether every document has its vector.
    pub fn is_done(&self) -> bool {
        self.done == self.pending.len()
    }

    /// The texts to embed next; empty when the run is done.
    pub fn next(&self) -> Vec<String> {
        self.pending[self.done..]
            .iter()
            .take(self.batch)
            .map(|document| document.text.clone())
            .collect()
    }

    /// Store the vectors of the texts [`Run::next`] gave, in their order.
    pub fn store(&mut self, index: &mut Index, vectors: Vec<Vec<f32>>) -> Result<()> {
        let batch = &self.pending[self.done..(self.done + self.batch).min(self.pending.len())];
        if vectors.len() != batch.len() {
            return Err(cl_core::Error::invalid(format!(
                "{} returned {} vectors for {} texts",
                self.model,
                vectors.len(),
                batch.len()
            )));
        }
        let rows: Vec<VectorRow> = batch
            .iter()
            .zip(vectors)
            .map(|(document, vector)| VectorRow {
                kind: document.kind.clone(),
                key: document.key.clone(),
                title: document.title.clone(),
                hash: document.hash.clone(),
                vector,
            })
            .collect();
        index.upsert_vectors(&rows)?;
        self.done += rows.len();
        Ok(())
    }

    /// Record that every vector of the kinds comes from this run's embedder.
    /// Does nothing while documents still wait.
    pub fn finish(&self, index: &Index) -> Result<()> {
        if !self.is_done() {
            return Ok(());
        }
        for kind in &self.kinds {
            index.set_meta(&format!("{MADE_BY}{kind}"), &self.model)?;
            index.set_meta(&format!("{WAITING}{kind}"), "0")?;
        }
        Ok(())
    }
}

/// Bring the stored vectors of `kinds` in line with `documents`: embed new
/// and changed documents, drop vectors of removed ones. After each batch
/// `on_batch` hears how far the run is and may stop it; what is stored stays,
/// and the next run embeds the rest. Returns where the run ended.
pub fn embed_documents_with(
    index: &mut Index,
    embedder: &dyn Embedder,
    kinds: &[&str],
    documents: &[Document],
    on_batch: &mut dyn FnMut(Progress) -> ControlFlow<()>,
) -> Result<Progress> {
    let mut run = Run::plan(index, embedder, kinds, documents)?;
    while !run.is_done() {
        let vectors = embedder.embed(&run.next())?;
        run.store(index, vectors)?;
        if on_batch(run.progress()).is_break() {
            break;
        }
    }
    run.finish(index)?;
    Ok(run.progress())
}

/// [`embed_documents_with`] to the end. Returns how many documents were
/// embedded.
pub fn embed_documents(
    index: &mut Index,
    embedder: &dyn Embedder,
    kinds: &[&str],
    documents: &[Document],
) -> Result<usize> {
    let progress = embed_documents_with(index, embedder, kinds, documents, &mut |_| {
        ControlFlow::Continue(())
    })?;
    Ok(progress.done)
}

/// Milliseconds [`refresh`] embeds for before it leaves the rest to a later
/// run; `u64::MAX` is no limit.
static INLINE_BUDGET: AtomicU64 = AtomicU64::new(u64::MAX);

/// Let [`refresh`] embed for about `budget` and leave the rest waiting
/// ([`behind`] then says so); `None` takes the limit away. The backend sets
/// this: an update holds its lock and its client's patience while it
/// embeds, and a first embedding with a neural model takes minutes. The
/// embedder that needs no model is through thousands of documents within
/// any budget, so for it nothing changes. A program that sets nothing
/// embeds everything where it stands.
///
/// It is time and not a count of documents, because a document takes one
/// model a hundred times as long as another.
pub fn set_inline_budget(budget: Option<Duration>) {
    let millis = budget.map_or(u64::MAX, |budget| {
        u64::try_from(budget.as_millis()).unwrap_or(u64::MAX - 1)
    });
    INLINE_BUDGET.store(millis, Ordering::Relaxed);
}

/// The budget [`set_inline_budget`] set; `None` is no limit.
fn inline_budget() -> Option<Duration> {
    match INLINE_BUDGET.load(Ordering::Relaxed) {
        u64::MAX => None,
        millis => Some(Duration::from_millis(millis)),
    }
}

/// [`embed_documents_with`] with the process embedder, within the inline
/// budget. A failing embedder (for example an unreachable Ollama) is
/// reported and leaves full-text search working.
pub fn refresh(index: &mut Index, kinds: &[&str], documents: &[Document]) {
    let Some(embedder) = embedder() else {
        return;
    };
    match embed_within(index, embedder.as_ref(), kinds, documents, inline_budget()) {
        Ok(progress) if progress.done < progress.total => log::info!(
            "{} of {} documents wait for their search vectors",
            progress.total - progress.done,
            progress.total
        ),
        Ok(_) => {}
        Err(error) => log::warn!("could not update search vectors: {error}"),
    }
}

/// [`refresh`] for one document that changed and is in the index already.
/// Its vector joins the others only when the same embedder made them;
/// otherwise the kind is marked as waiting ([`behind`]) and a whole run, the
/// background job's or a sync's, embeds it. When the embedder fails the kind
/// waits too, and the next document that is refreshed takes along what waits.
pub fn refresh_one(index: &mut Index, document: &Document) {
    let Some(embedder) = embedder() else {
        return;
    };
    if let Err(error) = embed_one(index, embedder.as_ref(), document) {
        log::warn!("could not update a search vector: {error}");
        let _ = index.set_meta(&format!("{WAITING}{}", document.kind), "1");
    }
}

fn embed_one(index: &mut Index, embedder: &dyn Embedder, document: &Document) -> Result<()> {
    let name = embedder.name();
    let recorded = index.meta(&format!("{MADE_BY}{}", document.kind))?;
    if recorded.as_deref() != Some(name.as_str()) {
        return index.set_meta(&format!("{WAITING}{}", document.kind), "1");
    }
    let kind = document.kind.as_str();
    if index.meta(&format!("{WAITING}{kind}"))?.as_deref() == Some("1") {
        let documents = index.documents(&[kind])?;
        return embed_within(index, embedder, &[kind], &documents, inline_budget()).map(|_| ());
    }
    let text = text_of(document);
    let hash = hash_of(&name, &text);
    let vector = embedder
        .embed(std::slice::from_ref(&text))?
        .pop()
        .ok_or_else(|| cl_core::Error::invalid(format!("{name} returned no vector")))?;
    index.upsert_vectors(&[VectorRow {
        kind: document.kind.clone(),
        key: document.key.clone(),
        title: document.title.clone(),
        hash,
        vector,
    }])
}

/// [`embed_documents_with`] that stops after the batch during which
/// `budget` ran out; `None` is no limit. It embeds at least one batch.
fn embed_within(
    index: &mut Index,
    embedder: &dyn Embedder,
    kinds: &[&str],
    documents: &[Document],
    budget: Option<Duration>,
) -> Result<Progress> {
    let started = Instant::now();
    embed_documents_with(index, embedder, kinds, documents, &mut |_| {
        if budget.is_some_and(|budget| started.elapsed() >= budget) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
}

/// The text of a search as a vector, with the kinds of document whose stored
/// vectors it can be compared with: those the same embedder made.
struct QueryVector {
    vector: Vec<f32>,
    kinds: Vec<String>,
}

impl QueryVector {
    /// The vector of `text` for a search of `kind`, or of every kind. `None`
    /// when `embedder` made none of the stored vectors, and then nothing is
    /// sent to it, or when it could not embed the text. One search embeds its
    /// text once, however many kinds it covers.
    fn of(
        index: &Index,
        embedder: &dyn Embedder,
        text: &str,
        kind: Option<&str>,
    ) -> Result<Option<Self>> {
        let name = embedder.name();
        let kinds: Vec<String> = match kind {
            Some(kind) => vec![kind.to_string()],
            None => index.vector_kinds()?,
        }
        .into_iter()
        .filter(|kind| made_by(index, kind, &name))
        .collect();
        if kinds.is_empty() {
            return Ok(None);
        }
        match embedder.embed_query(text) {
            Ok(vector) => Ok(Some(Self { vector, kinds })),
            Err(error) => {
                log::warn!("semantic search skipped: {error}");
                Ok(None)
            }
        }
    }

    /// The stored vectors of `kind` closest to the query, best first.
    fn nearest(&self, index: &Index, kind: &str, limit: usize) -> Result<Vec<Hit>> {
        if !self.kinds.iter().any(|k| k == kind) {
            return Ok(Vec::new());
        }
        index.nearest(&self.vector, Some(kind), limit)
    }
}

/// The hits of one kind for one search.
struct Ranked {
    /// The hits that answer the query by name (a note with that title, a
    /// symbol or file with that name), in their order.
    pinned: Vec<Hit>,
    /// The others, best first.
    rest: Vec<Hit>,
}

/// The hits of `kind` for `text`: full-text matches, merged with the vector
/// matches by reciprocal rank fusion when the search has a `query` vector.
fn ranked(
    index: &Index,
    query: Option<&QueryVector>,
    text: &str,
    kind: &str,
    limit: usize,
) -> Result<Ranked> {
    let pool = limit.saturating_mul(3).max(10);
    let tiered = index.search_tiered(text, Some(kind), pool)?;
    // Rank fusion only orders the hits that do not answer the query by name.
    let (pinned, lexical): (Vec<_>, Vec<_>) = tiered
        .into_iter()
        .partition(|(tier, _)| *tier < cl_index::PINNED_TIERS);
    let pinned: Vec<Hit> = pinned.into_iter().map(|(_, hit)| hit).collect();
    let lexical: Vec<Hit> = lexical.into_iter().map(|(_, hit)| hit).collect();
    let Some(query) = query else {
        return Ok(Ranked {
            pinned,
            rest: lexical,
        });
    };
    let semantic = query.nearest(index, kind, pool)?;
    let mut merged: HashMap<String, (f64, Hit)> = HashMap::new();
    for (rank, hit) in lexical.into_iter().enumerate() {
        let score = 1.0 / (RRF_K + rank as f64 + 1.0);
        merged.insert(hit.key.clone(), (score, hit));
    }
    for (rank, hit) in semantic
        .into_iter()
        .filter(|h| h.score >= MIN_SIMILARITY)
        .filter(|h| !pinned.iter().any(|p| p.key == h.key))
        .enumerate()
    {
        let score = 1.0 / (RRF_K + rank as f64 + 1.0);
        merged
            .entry(hit.key.clone())
            .and_modify(|(total, _)| *total += score)
            .or_insert((score, hit));
    }
    let mut rest: Vec<Hit> = merged
        .into_values()
        .map(|(score, mut hit)| {
            hit.score = score;
            hit
        })
        .collect();
    rest.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.key.cmp(&b.key)));
    Ok(Ranked { pinned, rest })
}

/// Up to `places` hits taken from the lists of the kinds in the order of
/// [`ROUND`], each list from its best hit on. A kind whose list is used up is
/// passed over, so the others take its places.
fn shared(mut lists: Vec<(&str, VecDeque<Hit>)>, places: usize) -> Vec<Hit> {
    let mut hits = Vec::new();
    while hits.len() < places && lists.iter().any(|(_, list)| !list.is_empty()) {
        for kind in ROUND {
            if hits.len() == places {
                break;
            }
            let next = lists
                .iter_mut()
                .find(|(of, _)| *of == kind)
                .and_then(|(_, list)| list.pop_front());
            hits.extend(next);
        }
    }
    hits
}

/// Search with full-text and vector matches merged by reciprocal rank
/// fusion. Without an embedder this is plain full-text search.
///
/// A search of one `kind` lists the best hits of that kind. A search of every
/// kind ranks each kind by itself and shares the places between them (see
/// [`ROUND`]): a short document, such as a symbol, outscores a long note on
/// the same words and the same meaning, so one ranking of all kinds would
/// list symbols alone wherever many of them match. The hits that answer the
/// query by name come first in both. A score compares hits of one kind only.
pub fn search_with(
    index: &Index,
    embedder: Option<&dyn Embedder>,
    text: &str,
    kind: Option<&str>,
    limit: usize,
) -> Result<Vec<Hit>> {
    let query = match embedder {
        Some(embedder) => QueryVector::of(index, embedder, text, kind)?,
        None => None,
    };
    let mut hits = match kind {
        Some(kind) => {
            let Ranked { mut pinned, rest } = ranked(index, query.as_ref(), text, kind, limit)?;
            pinned.extend(rest);
            pinned
        }
        None => {
            let mut pinned = Vec::new();
            let mut lists = Vec::new();
            for kind in KINDS {
                let of_kind = ranked(index, query.as_ref(), text, kind, limit)?;
                pinned.extend(of_kind.pinned);
                lists.push((kind, VecDeque::from(of_kind.rest)));
            }
            // A pinned hit's score holds its tier: a note titled like the
            // text, then a symbol or file named like it.
            pinned.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.key.cmp(&b.key)));
            let places = limit.saturating_sub(pinned.len());
            pinned.extend(shared(lists, places));
            pinned
        }
    };
    hits.truncate(limit);
    for hit in &mut hits {
        if hit.snippet.is_empty() {
            hit.snippet = index.document_opening(&hit.kind, &hit.key, OPENING_CHARS)?;
        }
    }
    Ok(hits)
}

/// [`search_with`] using the process embedder.
pub fn search(index: &Index, text: &str, kind: Option<&str>, limit: usize) -> Result<Vec<Hit>> {
    search_with(index, embedder().as_deref(), text, kind, limit)
}

#[cfg(test)]
mod tests;
