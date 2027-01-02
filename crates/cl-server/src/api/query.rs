//! Looking things up: files, symbols, context, the graph, search and ask.

use super::*;

pub(super) async fn list_files(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<cl_core::FileRecord>> {
    blocking(move || Repo::open(&state, &id)?.index()?.files()).await
}

#[derive(Deserialize)]
pub(super) struct SymbolsQuery {
    #[serde(default)]
    q: String,
    file: Option<String>,
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    50
}

pub(super) async fn find_symbols(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<SymbolsQuery>,
) -> Api<Vec<cl_core::Symbol>> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        match &q.file {
            Some(file) => index.symbols_in_file(file),
            None => index.find_symbols(&q.q, q.limit.min(500)),
        }
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct NameQuery {
    name: String,
}

pub(super) async fn symbol_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<NameQuery>,
) -> Api<cl_wiki::query::SymbolDetail> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cl_wiki::query::symbol_detail(&repo.root, &repo.index()?, &q.name)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct TargetQuery {
    pub(super) target: String,
}

pub(super) async fn context(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<TargetQuery>,
) -> Api<cl_wiki::query::Context> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cl_wiki::query::context(&repo.root, &repo.index()?, &q.target)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct PathQuery {
    from: String,
    to: String,
}

pub(super) async fn dependency_path(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<PathQuery>,
) -> Api<Vec<String>> {
    blocking(move || {
        cl_wiki::query::dependency_path(&Repo::open(&state, &id)?.index()?, &q.from, &q.to)
    })
    .await
}

#[derive(Serialize)]
pub(super) struct GraphNode {
    id: String,
    name: String,
    kind: String,
    file: String,
    x: f32,
    y: f32,
    rank: f64,
    community: usize,
}

#[derive(Serialize)]
pub(super) struct GraphData {
    nodes: Vec<GraphNode>,
    /// `[source index, target index]` pairs into `nodes`.
    edges: Vec<[u32; 2]>,
}

pub(super) async fn graph(State(state): State<AppState>, Path(id): Path<String>) -> Api<GraphData> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        let symbols: std::collections::HashMap<String, cl_core::Symbol> = index
            .symbols()?
            .into_iter()
            .map(|s| (s.qualified.clone(), s))
            .collect();
        let mut position = std::collections::HashMap::new();
        let mut nodes = Vec::new();
        for (node, m) in index.metrics()? {
            let Some(symbol) = symbols.get(&node) else {
                continue;
            };
            position.insert(node.clone(), nodes.len() as u32);
            nodes.push(GraphNode {
                id: node,
                name: symbol.name.clone(),
                kind: symbol.kind.as_str().to_string(),
                file: symbol.file.clone(),
                x: m.x,
                y: m.y,
                rank: m.pagerank,
                community: m.community,
            });
        }
        let mut edges: Vec<[u32; 2]> = index
            .edges()?
            .iter()
            .filter(|e| cl_wiki::analyze::DEPENDENCY_KINDS.contains(&e.kind))
            .filter_map(|e| Some([*position.get(&e.src)?, *position.get(&e.dst)?]))
            .collect();
        edges.sort_unstable();
        edges.dedup();
        Ok(GraphData { nodes, edges })
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct SearchQuery {
    q: String,
    kind: Option<String>,
    #[serde(default = "default_search_limit")]
    limit: usize,
    /// `text` searches the words alone and sends nothing to the embedder:
    /// fast enough to ask again at each pause in typing. Anything else, or
    /// nothing, merges in the embedder's matches.
    #[serde(default)]
    mode: Option<String>,
}

pub(super) fn default_search_limit() -> usize {
    20
}

pub(super) async fn search(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<SearchQuery>,
) -> Api<Vec<cl_wiki::query::Found>> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let index = repo.index()?;
        let (kind, limit) = (q.kind.as_deref(), q.limit.min(100));
        let hits = if q.mode.as_deref() == Some("text") {
            cl_wiki::semantic::search_with(&index, None, &q.q, kind, limit)?
        } else {
            cl_wiki::semantic::search(&index, &q.q, kind, limit)?
        };
        Ok(cl_wiki::query::with_sentences(&repo.root, hits))
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct AskBody {
    question: String,
}

pub(super) async fn ask(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AskBody>,
) -> Api<cl_wiki::query::Answer> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let index = repo.index()?;
        // The summaries of the notes that match best. Whoever asks is an
        // agent, which reads on from there.
        cl_wiki::query::answer(&repo.root, &index, &body.question)
    })
    .await
}
