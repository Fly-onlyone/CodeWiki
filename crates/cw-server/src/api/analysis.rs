//! Analysis of the history, the health, the tests and the security of a repository.

use super::*;

/// Commit history per file: authors, bus factor and change partners.
pub(super) async fn history(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cw_wiki::gitintel::GitIntel> {
    blocking(move || cw_wiki::gitintel::load(&Repo::open(&state, &id)?.index()?)).await
}

#[derive(Deserialize)]
pub(super) struct LimitQuery {
    #[serde(default = "default_search_limit")]
    limit: usize,
}

pub(super) async fn hotspots(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<LimitQuery>,
) -> Api<Vec<cw_wiki::gitintel::Hotspot>> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        let intel = cw_wiki::gitintel::load(&index)?;
        cw_wiki::gitintel::hotspots(&index, &intel, q.limit.min(200))
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct FileQuery {
    path: String,
}

pub(super) async fn file_risk(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<FileQuery>,
) -> Api<cw_wiki::gitintel::FileRisk> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        let intel = cw_wiki::gitintel::load(&index)?;
        cw_wiki::gitintel::file_risk(&index, &intel, &q.path.replace('\\', "/"))
    })
    .await
}

pub(super) async fn blast_radius(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<FileQuery>,
) -> Api<cw_wiki::gitintel::BlastRadius> {
    blocking(move || {
        let index = Repo::open(&state, &id)?.index()?;
        cw_wiki::gitintel::blast_radius(&index, &q.path.replace('\\', "/"))
    })
    .await
}

#[derive(Deserialize, Default)]
pub(super) struct ChangeBody {
    /// Changed files; when empty, the working tree's changes are used.
    #[serde(default)]
    files: Vec<String>,
}

pub(super) async fn change_risk(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<ChangeBody>>,
) -> Api<cw_wiki::gitintel::ChangeRisk> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let index = repo.index()?;
        let intel = cw_wiki::gitintel::load(&index)?;
        let mut files = body.map(|b| b.0.files).unwrap_or_default();
        if files.is_empty() {
            files = cw_wiki::gitintel::working_tree_changes(&repo.root);
        }
        let files: Vec<String> = files.iter().map(|f| f.replace('\\', "/")).collect();
        cw_wiki::gitintel::change_risk(&index, &intel, &files)
    })
    .await
}

pub(super) async fn dead_code(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<cw_wiki::health::DeadSymbol>> {
    blocking(move || cw_wiki::health::dead_code(&Repo::open(&state, &id)?.index()?)).await
}

pub(super) async fn doc_drift(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cw_wiki::health::DocReport> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cw_wiki::health::doc_drift(&repo.root, &repo.index()?)
    })
    .await
}

pub(super) async fn file_health(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<cw_wiki::health::FileHealth>> {
    blocking(move || cw_wiki::health::file_health(&Repo::open(&state, &id)?.index()?)).await
}

pub(super) async fn list_decisions(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<Vec<cw_wiki::decisions::Decision>> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cw_wiki::decisions::list(&repo.root, &repo.index()?)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct NewDecision {
    title: String,
}

pub(super) async fn create_decision(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<NewDecision>,
) -> Api<Value> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let path = cw_wiki::decisions::create(&repo.root, &body.title)?;
        Ok(json!({ "path": path }))
    })
    .await
}

pub(super) async fn why(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<TargetQuery>,
) -> Api<cw_wiki::decisions::Why> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        cw_wiki::decisions::why(&repo.root, &repo.index()?, &q.target)
    })
    .await
}

pub(super) async fn test_map(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Api<cw_wiki::testmap::TestMap> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let mut map = cw_wiki::testmap::test_map(&repo.root, &repo.index()?)?;
        // A vault that cannot be read leaves the files without a note.
        if let Ok(meta) = cw_vault::VaultMeta::load(&repo.vault()) {
            cw_wiki::suites::name_notes(&meta, &mut map.test_files, &mut []);
        }
        Ok(map)
    })
    .await
}

pub(super) async fn impacted_tests(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<ChangeBody>>,
) -> Api<cw_wiki::testmap::Impact> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let mut files = body.map(|b| b.0.files).unwrap_or_default();
        if files.is_empty() {
            files = cw_wiki::gitintel::working_tree_changes(&repo.root);
        }
        let mut impact = cw_wiki::testmap::impacted_tests(&repo.root, &repo.index()?, &files)?;
        if let Ok(meta) = cw_vault::VaultMeta::load(&repo.vault()) {
            cw_wiki::suites::name_notes(&meta, &mut [], &mut impact.test_files);
        }
        Ok(impact)
    })
    .await
}

/// Coverage imported earlier; without one, a report found in a conventional
/// place in the repository is read but not stored.
pub(super) async fn coverage(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<LimitQuery>,
) -> Api<cw_wiki::coverage::CoverageReport> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let index = repo.index()?;
        let data = match cw_wiki::coverage::load(&index)? {
            Some(data) => data,
            None => cw_wiki::coverage::import(&repo.root, &index, None)?,
        };
        cw_wiki::coverage::report(&index, &data, q.limit.min(200))
    })
    .await
}

#[derive(Deserialize, Default)]
pub(super) struct CoverageBody {
    /// Report path relative to the repository root. When neither this nor
    /// `text` is given, conventional locations are tried.
    report: Option<String>,
    /// Report content, for a backend that cannot see the file.
    text: Option<String>,
    #[serde(default = "default_search_limit")]
    limit: usize,
}

pub(super) async fn import_coverage(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<CoverageBody>>,
) -> Api<cw_wiki::coverage::CoverageReport> {
    blocking(move || {
        let repo = Repo::open(&state, &id)?;
        let body = body.map(|b| b.0).unwrap_or_default();
        let _guard = state.0.write_lock.lock().unwrap_or_else(|p| p.into_inner());
        let index = repo.index()?;
        let data = match (&body.text, &body.report) {
            (Some(text), _) => cw_wiki::coverage::import_text(&index, text, "inline")?,
            (None, Some(report)) => {
                // The API reads files inside the repository only.
                let rel = std::path::Path::new(report);
                let inside = rel.components().all(|c| {
                    matches!(
                        c,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )
                });
                if !inside {
                    return Err(Error::invalid(
                        "`report` must be a path inside the repository",
                    ));
                }
                cw_wiki::coverage::import(&repo.root, &index, Some(rel))?
            }
            (None, None) => cw_wiki::coverage::import(&repo.root, &index, None)?,
        };
        cw_wiki::coverage::save(&index, &data)?;
        cw_wiki::coverage::report(&index, &data, body.limit.min(200))
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct SecurityQuery {
    /// Lowest level to return: `note`, `warning` or `error`.
    level: Option<String>,
}

pub(super) async fn security(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<SecurityQuery>,
) -> Api<Vec<cw_wiki::security::SecurityFinding>> {
    blocking(move || {
        let floor = match q.level.as_deref() {
            None | Some("") => cw_wiki::ci::Level::Note,
            Some(text) => cw_wiki::ci::Level::parse(text).ok_or_else(|| {
                Error::invalid(format!(
                    "unknown level '{text}'; use note, warning or error"
                ))
            })?,
        };
        let repo = Repo::open(&state, &id)?;
        let mut findings = cw_wiki::security::scan(&repo.root, &repo.index()?)?;
        findings.retain(|f| f.level >= floor);
        Ok(findings)
    })
    .await
}

pub(super) async fn refactor(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<LimitQuery>,
) -> Api<Vec<cw_wiki::refactor::Suggestion>> {
    blocking(move || {
        let mut plan = cw_wiki::refactor::plan(&Repo::open(&state, &id)?.index()?)?;
        plan.truncate(q.limit.min(200));
        Ok(plan)
    })
    .await
}
