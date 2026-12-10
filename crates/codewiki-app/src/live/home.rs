//! Home: the page the app starts on, with every registered project, and
//! what it lists, matches and says of each.

use super::*;

/// Whether coding agents are kept out of a project's registered folder.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Kept {
    /// Nothing in the list covers the folder.
    #[default]
    Open,
    /// An entry for exactly this folder covers it.
    Own,
    /// This entry, a parent folder, covers it: alone, or beside an entry for
    /// exactly this folder, whose removal would not let agents in.
    Under(PathBuf),
    /// Nothing covers the folder, but this entry lies inside it, so agents
    /// get no CodeWiki for the project.
    Contains(PathBuf),
}

/// The state of a project that has none of its own.
pub static OPEN: Kept = Kept::Open;

/// How `entries` keep agents out of `folder`. A parent entry wins over the
/// folder's own: removing the own entry would leave the folder kept. It
/// looks at the file system (a link is followed), so the app works it out
/// when Home's data is refreshed, never while a page is built.
pub fn kept_by(entries: &[PathBuf], folder: &str) -> Kept {
    use cw_core::agents_off::{self, Block};
    let folder = Path::new(folder);
    if !folder.is_absolute() {
        return Kept::Open;
    }
    let lower = |path: &Path| {
        agents_off::normalize(path, Path::new(""))
            .to_string_lossy()
            .to_lowercase()
    };
    let covers =
        |entry: &&PathBuf| agents_off::covering(std::slice::from_ref(*entry), folder).is_some();
    let (own, parents): (Vec<&PathBuf>, Vec<&PathBuf>) = entries
        .iter()
        .filter(covers)
        .partition(|entry| lower(entry) == lower(folder));
    if let Some(parent) = parents.first() {
        return Kept::Under((*parent).clone());
    }
    if !own.is_empty() {
        return Kept::Own;
    }
    match agents_off::blocking(entries, folder) {
        Some(Block::Contains(entry)) => Kept::Contains(entry),
        _ => Kept::Open,
    }
}

/// A registered repository, as Home lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Project<'a> {
    pub id: &'a str,
    pub name: &'a str,
    /// The repository's folder.
    pub path: &'a str,
    /// Whether coding agents are kept out of the folder.
    pub kept: &'a Kept,
    /// How many linked git worktrees of the repository are registered and
    /// there. They are no projects and have no rows of their own.
    pub worktrees: usize,
    /// For a linked worktree, which is listed only while it is the open
    /// repository: the name of the repository it belongs to.
    pub worktree_of: Option<&'a str>,
}

/// Whether Home shows its search field: when it lists any project, which
/// the field filters. `listed` is how many it lists. The app asks too,
/// before it gives the field the focus: a field that is not drawn would take
/// the keys from everything.
pub fn home_has_search(listed: usize) -> bool {
    listed > 0
}

/// What Home is made from.
pub struct HomeInput<'a> {
    /// The registered repositories whose folders are there.
    pub projects: &'a [Project<'a>],
    /// Folders of the repositories opened in the app, newest first.
    pub recent: &'a [String],
    /// Id of the open repository.
    pub current: Option<&'a str>,
    /// Name of the open repository, when it has no wiki yet.
    pub no_wiki: Option<&'a str>,
    /// The registered repositories whose folders are not found.
    pub missing: &'a [Project<'a>],
    /// The newer version that waits to be installed. Home has no toolbar,
    /// where the offer otherwise is.
    pub update: Option<&'a str>,
    /// What is typed in the search field. While it is not blank, the list
    /// holds only the projects it matches ([`home_matches`]).
    pub query: &'a str,
    /// The row of that filtered list a key would open. Past the last row, it
    /// is the last.
    pub highlight: usize,
}

/// The page the app starts on: a way to open a folder, and every registered
/// repository, the ones opened most recently first.
pub fn home_page(home: &HomeInput) -> Doc {
    // Home fills the window, so it carries the app's name, as a welcome
    // screen does.
    let mut doc = Doc::new("CodeWiki").lead("Open a project, or pick up one you opened before.");
    doc.push(Block::Logo);
    if let Some(version) = home.update {
        doc.push(Block::Alert {
            tone: Tone::Info,
            text: format!("CodeWiki {version} is available."),
            button: Some((format!("Update to {version}"), Action::InstallUpdate)),
        });
    }
    if let Some(name) = home.no_wiki {
        doc.push(Block::Alert {
            tone: Tone::Info,
            text: format!("{name} has no wiki yet. Sync indexes its code and writes one."),
            button: Some(("Sync".into(), Action::Sync)),
        });
    }
    if home_has_search(home.projects.len()) {
        doc.push(Block::Search);
    }
    let filtering = !home.query.trim().is_empty();
    doc.push(Block::Rows(vec![
        Row::new(icons::FOLDER, "Open folder…", Action::OpenFolder).detail(
            "Choose a project. Sync then indexes its code and writes the wiki into an \
             obsidian folder inside it.",
        ),
    ]));
    if home.projects.is_empty() && home.missing.is_empty() {
        doc.push(Block::Empty(
            "No projects yet. Open a folder to add one.".into(),
        ));
        return doc;
    }
    if !home.projects.is_empty() {
        doc.heading("Recent projects");
        let shown = if filtering {
            home_matches(home.projects, home.recent, home.query)
        } else {
            by_recency(home.projects, home.recent)
        };
        // The highlight only shows while the list is filtered.
        let highlighted = filtering.then(|| home.highlight.min(shown.len().saturating_sub(1)));
        if shown.is_empty() {
            doc.push(Block::Empty("No recent project matches".into()));
        } else {
            doc.push(Block::Rows(
                shown
                    .into_iter()
                    .enumerate()
                    .map(|(index, project)| {
                        let open = home.current == Some(project.id);
                        project_row(project, open, highlighted == Some(index))
                    })
                    .collect(),
            ));
        }
    }
    // While the list is filtered it is the only thing on the page.
    if !home.missing.is_empty() && !filtering {
        // A folder can be away for a while: a drive that is not plugged in,
        // a share that is offline. So the project stays until the user
        // removes it.
        doc.heading("Folder not found");
        doc.push(Block::Text(vec![text(
            "These projects stay on the list and open again once their folders are back. \
             Remove takes a project off the list; nothing on disk is deleted.",
        )]));
        let mut missing = home.missing.to_vec();
        missing.sort_by_key(|project| project.name.to_lowercase());
        for project in missing {
            doc.push(Block::Setting {
                label: project.name.into(),
                value: project.path.into(),
                button: Some(("Remove".into(), Action::ForgetRepo(project.id.to_string()))),
            });
        }
    }
    doc
}

/// A project's row on Home: its marks and folder, and its asides, to keep
/// agents out or let them in and to take it off the list. `open` says that
/// it is the open project, `highlighted` that a key would open it.
fn project_row(project: Project, open: bool, highlighted: bool) -> Row {
    // The marks go first: a long path is cut short at its end.
    let mut detail = String::new();
    if open {
        detail.push_str("Open now · ");
    }
    if let Some(main) = project.worktree_of {
        detail.push_str(&format!("Worktree of {main} · "));
    }
    match project.worktrees {
        0 => {}
        1 => detail.push_str("1 worktree · "),
        n => detail.push_str(&format!("{n} worktrees · ")),
    }
    // Short, so that the project's own path stays readable;
    // Settings lists the entry in full.
    let name = |entry: &PathBuf| {
        entry.file_name().map_or_else(
            || entry.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    };
    match project.kept {
        Kept::Open => {}
        Kept::Own => detail.push_str("Kept from agents · "),
        Kept::Under(entry) => {
            detail.push_str(&format!("Kept from agents by {} · ", name(entry)));
        }
        Kept::Contains(entry) => {
            detail.push_str(&format!("Kept from agents (contains {}) · ", name(entry)));
        }
    }
    detail.push_str(project.path);
    let row = Row::new(
        icons::REPOSITORY,
        project.name,
        Action::OpenRepo(project.id.to_string()),
    )
    .detail(detail)
    .selected(open)
    .highlighted(highlighted);
    // A parent entry is changed in Settings: removing it
    // would let agents into other projects too. So is an
    // entry inside the project, which is not the project's.
    // The shield is filled while the project itself is kept.
    let settings = Action::Settings(Some(Category::Repositories));
    let agents = match project.kept {
        Kept::Open => Aside::new(
            icons::KEEP_OUT,
            "Keep agents out",
            Action::KeepAgentsOut(project.path.to_string()),
        ),
        Kept::Own => Aside::new(
            icons::KEPT,
            "Let agents in",
            Action::LetAgentsIn(project.path.to_string()),
        )
        .on(true),
        Kept::Under(_) => Aside::new(
            icons::KEPT,
            "Kept by a folder above. Change it in Settings",
            settings,
        )
        .on(true),
        Kept::Contains(_) => Aside::new(
            icons::KEEP_OUT,
            "A folder inside is kept. Change it in Settings",
            settings,
        ),
    };
    // Takes the project off the list, the open one too, which
    // then closes. Nothing on disk is deleted.
    row.aside(agents).aside(Aside::new(
        icons::CLOSE,
        "Remove from list",
        Action::ForgetRepo(project.id.to_string()),
    ))
}

/// `projects` in the order of `recent`, then the ones never opened in the
/// app, by name.
pub(super) fn by_recency<'a>(projects: &[Project<'a>], recent: &[String]) -> Vec<Project<'a>> {
    let mut ordered: Vec<Project> = recent
        .iter()
        .filter_map(|path| projects.iter().find(|project| project.path == path))
        .copied()
        .collect();
    let mut rest: Vec<Project> = projects
        .iter()
        .filter(|project| !recent.iter().any(|path| path == project.path))
        .copied()
        .collect();
    rest.sort_by_key(|project| project.name.to_lowercase());
    ordered.extend(rest);
    ordered
}

/// The projects Home lists that `query` matches, ignoring case: those whose
/// name holds it, then those whose folder matches it ([`path_matches`]),
/// each in the order of the list ([`by_recency`]). None for a blank query.
pub fn home_matches<'a>(
    projects: &[Project<'a>],
    recent: &[String],
    query: &str,
) -> Vec<Project<'a>> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let (mut by_name, mut by_path) = (Vec::new(), Vec::new());
    for project in by_recency(projects, recent) {
        if project.name.to_lowercase().contains(&query) {
            by_name.push(project);
        } else if path_matches(project.path, &query) {
            by_path.push(project);
        }
    }
    by_name.extend(by_path);
    by_name
}

/// Whether the folder `path` matches `query`, ignoring case: only where a
/// folder name, or a word in one, starts with it, or anywhere for a query
/// that holds a separator ([`crate::find::word_start`], which the sidebar's
/// filter shares).
pub(super) fn path_matches(path: &str, query: &str) -> bool {
    crate::find::word_start(path, query).is_some()
}
