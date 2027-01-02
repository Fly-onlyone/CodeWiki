//! What the software does, as the backend tells it (`GET /features`): the
//! features of a repository with their notes, or its packages where nobody
//! wrote a list of features yet. And the one choice the user has about it:
//! whether the sidebar shows the wiki by feature or by folder.
//!
//! A backend from before the route answers 404. The app then has no [`View`]
//! and shows the wiki by folder, as it always did.

use serde_json::Value;

use crate::prefs;

/// The setting that keeps the choice of the sidebar's view, one for every
/// repository.
const SIDEBAR_VIEW: &str = "sidebar_view";

/// A part of a feature, or of what is behind the scenes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub says: String,
    /// The vault paths of its notes.
    pub notes: Vec<String>,
}

/// One step of what happens when the feature is used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub does: String,
    /// The note to read; `None` once it is gone.
    pub note: Option<String>,
    /// What the note adds to the step.
    pub says: String,
}

/// A name a reader meets in the code, and the note about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub name: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Feature {
    pub name: String,
    /// One of the names of `icons::feature_icon`.
    pub icon: String,
    pub says: String,
    /// The note about the feature itself, which no list of notes holds.
    pub note: Option<String>,
    /// The notes of no part.
    pub notes: Vec<String>,
    pub parts: Vec<Part>,
    pub steps_title: String,
    pub steps: Vec<Step>,
    pub places: Vec<Place>,
    /// The names of the features that are close to it.
    pub close: Vec<String>,
}

impl Feature {
    /// The place among the steps of the one that names the note at `path`.
    pub fn step_of(&self, path: &str) -> Option<usize> {
        self.steps
            .iter()
            .position(|step| step.note.as_deref() == Some(path))
    }
}

/// A package of the code, where there is no list of features.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub note: String,
    pub says: String,
    /// How many notes its folder holds.
    pub notes: u64,
}

/// The answer of the route.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    /// Whether the repository has a list of features.
    pub listed: bool,
    /// Why the list cannot be read, when it cannot.
    pub fault: Option<String>,
    /// The coding agent that wrote the list.
    pub model: Option<String>,
    /// Whether a person wrote or changed it.
    pub edited: bool,
    /// What the software is called and is.
    pub name: String,
    pub says: String,
    pub features: Vec<Feature>,
    pub behind: Vec<Part>,
    pub tests: Vec<String>,
    pub not_placed: Vec<String>,
    pub packages: Vec<Package>,
}

impl View {
    pub fn feature(&self, name: &str) -> Option<&Feature> {
        self.features.iter().find(|feature| feature.name == name)
    }

    /// Who made the list, in a sentence.
    pub fn made_by(&self) -> String {
        match (&self.model, self.edited) {
            _ if !self.listed => "These are the packages of the code.".into(),
            (Some(model), false) => format!("{model} wrote this list."),
            (Some(model), true) => format!("{model} wrote this list, and a person changed it."),
            (None, _) => "A person wrote this list.".into(),
        }
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn some_text(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// The items of an array, each as `read` takes it; one that it cannot take is
/// left out, and something that is no array has none.
fn list<T>(value: &Value, read: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(read)
        .collect()
}

fn part(value: &Value) -> Option<Part> {
    Some(Part {
        name: some_text(&value["name"])?,
        says: text(&value["says"]),
        notes: list(&value["notes"], some_text),
    })
}

fn feature(value: &Value) -> Option<Feature> {
    Some(Feature {
        name: some_text(&value["name"])?,
        icon: text(&value["icon"]),
        says: text(&value["says"]),
        note: some_text(&value["note"]),
        notes: list(&value["notes"], some_text),
        parts: list(&value["parts"], part),
        steps_title: text(&value["steps_title"]),
        steps: list(&value["steps"], |step| {
            Some(Step {
                does: some_text(&step["does"])?,
                note: some_text(&step["note"]),
                says: text(&step["says"]),
            })
        }),
        places: list(&value["places"], |place| {
            Some(Place {
                name: some_text(&place["name"])?,
                note: some_text(&place["note"]),
            })
        }),
        close: list(&value["close"], some_text),
    })
}

/// The answer of the route, whatever fields it lacks or has more of: another
/// version of the backend may have written it.
pub fn parse(value: &Value) -> View {
    View {
        listed: value["listed"].as_bool().unwrap_or(false),
        fault: some_text(&value["fault"]),
        model: some_text(&value["model"]),
        edited: value["edited"].as_bool().unwrap_or(false),
        name: text(&value["name"]),
        says: text(&value["says"]),
        features: list(&value["features"], feature),
        behind: list(&value["behind"], part),
        tests: list(&value["tests"], some_text),
        not_placed: list(&value["not_placed"], some_text),
        packages: list(&value["packages"], |package| {
            Some(Package {
                name: some_text(&package["name"])?,
                note: some_text(&package["note"])?,
                says: text(&package["says"]),
                notes: package["notes"].as_u64().unwrap_or(0),
            })
        }),
    }
}

/// What the sidebar shows the wiki by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sidebar {
    Features,
    Folders,
}

impl Sidebar {
    pub const ALL: [Self; 2] = [Self::Features, Self::Folders];

    /// The word the choice is kept as.
    fn key(self) -> &'static str {
        match self {
            Self::Features => "features",
            Self::Folders => "folders",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Features => "Features",
            Self::Folders => "Folders",
        }
    }

    fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|view| view.key() == key)
    }

    /// The user's choice, `None` until they made one.
    pub fn chosen() -> Option<Self> {
        prefs::read(SIDEBAR_VIEW).and_then(|key| Self::parse(&key))
    }

    pub fn store(self) {
        prefs::write(SIDEBAR_VIEW, self.key());
    }

    /// What the sidebar shows when the user chose `chosen` and the backend
    /// answered `view`: until there is a choice, the features where somebody
    /// wrote them.
    pub fn in_effect(chosen: Option<Self>, view: Option<&View>) -> Self {
        match (view, chosen) {
            (None, _) => Self::Folders,
            (Some(_), Some(chosen)) => chosen,
            (Some(view), None) if view.listed => Self::Features,
            (Some(_), None) => Self::Folders,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_whole_answer_is_read() {
        let view = parse(&json!({
            "listed": true,
            "model": "Claude",
            "edited": true,
            "name": "Feather",
            "says": "A fast IDE.",
            "features": [{
                "name": "Git",
                "icon": "branch",
                "says": "Commits and branches.",
                "note": "Features/Git (feature).md",
                "notes": ["01-Core/git/Repository.md"],
                "parts": [{
                    "name": "The Commit Window",
                    "says": "Choose files.",
                    "notes": ["01-Core/git_ui/Commit Panel Module.md"]
                }],
                "steps_title": "How A Commit Happens",
                "steps": [
                    {
                        "does": "You tick files.",
                        "note": "01-Core/git_ui/Commit Panel Module.md",
                        "says": "It shows the changes."
                    },
                    { "does": "Git writes the commit." }
                ],
                "places": [{ "name": "git_ui", "note": "01-Core/git_ui/_index.md" }, { "name": "gone" }],
                "close": ["Editing"]
            }],
            "behind": [{ "name": "The Framework", "says": "", "notes": ["01-Core/gpui/App.md"] }],
            "tests": ["01-Core/evals/Before.md"],
            "not_placed": ["01-Core/new/New.md"],
            "packages": []
        }));
        assert!(view.listed && view.edited);
        assert_eq!(view.fault, None);
        let git = view.feature("Git").unwrap();
        assert_eq!(git.icon, "branch");
        assert_eq!(git.note.as_deref(), Some("Features/Git (feature).md"));
        assert_eq!(git.parts[0].notes.len(), 1);
        assert_eq!(git.steps_title, "How A Commit Happens");
        assert_eq!(git.steps[1].note, None);
        assert_eq!(git.places[1].note, None);
        assert_eq!(git.close, ["Editing"]);
        assert_eq!(
            git.step_of("01-Core/git_ui/Commit Panel Module.md"),
            Some(0)
        );
        assert_eq!(git.step_of("01-Core/git/Repository.md"), None);
        assert_eq!(view.behind[0].name, "The Framework");
        assert_eq!((view.tests.len(), view.not_placed.len()), (1, 1));
        assert_eq!(
            view.made_by(),
            "Claude wrote this list, and a person changed it."
        );
        assert!(view.feature("Editing").is_none());
    }

    #[test]
    fn what_is_missing_or_unknown_is_no_error() {
        assert_eq!(parse(&json!({})), View::default());
        assert_eq!(parse(&Value::Null), View::default());
        let view = parse(&json!({
            "listed": true,
            "mood": "sunny",
            "features": [
                { "name": "Git", "color": "red", "parts": [{ "says": "no name" }] },
                { "says": "no name" },
                "no feature"
            ],
            "tests": "no list"
        }));
        assert_eq!(view.features.len(), 1);
        assert!(view.features[0].notes.is_empty());
        assert!(view.features[0].parts.is_empty());
        assert!(view.tests.is_empty());
    }

    #[test]
    fn a_repository_without_a_list_has_its_packages() {
        let view = parse(&json!({
            "listed": false,
            "fault": "features.json cannot be read",
            "packages": [
                { "name": "cl-core", "note": "01-Core/cl-core/cl-core.md", "says": "Paths.", "notes": 12 },
                { "name": "no note" }
            ]
        }));
        assert_eq!(view.packages.len(), 1);
        assert_eq!(view.packages[0].notes, 12);
        assert_eq!(view.fault.as_deref(), Some("features.json cannot be read"));
        assert_eq!(view.made_by(), "These are the packages of the code.");
    }

    #[test]
    fn the_sidebar_shows_features_where_there_are_some_until_the_user_chooses() {
        let listed = View {
            listed: true,
            ..View::default()
        };
        let bare = View::default();
        assert_eq!(Sidebar::in_effect(None, Some(&listed)), Sidebar::Features);
        assert_eq!(Sidebar::in_effect(None, Some(&bare)), Sidebar::Folders);
        for chosen in Sidebar::ALL {
            assert_eq!(Sidebar::in_effect(Some(chosen), Some(&listed)), chosen);
            assert_eq!(Sidebar::in_effect(Some(chosen), Some(&bare)), chosen);
            // A backend that knows no features.
            assert_eq!(Sidebar::in_effect(Some(chosen), None), Sidebar::Folders);
            assert_eq!(Sidebar::parse(chosen.key()), Some(chosen));
        }
        assert_eq!(Sidebar::parse("sideways"), None);
    }
}
