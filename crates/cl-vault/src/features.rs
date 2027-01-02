//! What the software does: the list of its features, in plain words, kept in
//! `.codelore/features.json` and committed with the wiki.
//!
//! A feature names the notes that belong to it by rules ([`Feature::members`]),
//! so that a new note of a folder finds its feature by itself. A coding agent
//! writes the list, and a person may edit the file. Which of the two it was
//! last is read from [`Features::written`].

use std::path::{Path, PathBuf};

use cl_core::{Error, Result, sha256_hex};
use serde::{Deserialize, Serialize};

use crate::manifest::VaultMeta;

const FILE: &str = "features.json";
/// The folder of the vault with one note for each feature.
pub const FEATURES_FOLDER: &str = "Features";
/// The version of the file this CodeLore reads and writes.
pub const FEATURES_SCHEMA: u32 = 1;
/// What a proposal about the list names where others name a note.
pub const FEATURES_PROPOSAL: &str = "features";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Features {
    pub schema: u32,
    /// The agent that wrote the list, as it names itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Commit the repository stood at then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// [`Features::hash`] of the list as CodeLore wrote it. Another hash now,
    /// or none, means that a person edited the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub written: Option<String>,
    /// What the software is called and is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<Project>,
    #[serde(default)]
    pub features: Vec<Feature>,
    /// What keeps the software going and is no feature: shared parts, the
    /// build, tools. Listed behind the scenes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub behind: Vec<Part>,
}

impl Default for Features {
    fn default() -> Self {
        Self {
            schema: FEATURES_SCHEMA,
            model: None,
            commit: None,
            written: None,
            project: None,
            features: Vec::new(),
            behind: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    /// One sentence.
    pub says: String,
}

/// One thing the software does for the person who uses it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feature {
    pub name: String,
    /// One of the names of icons an app knows; another is drawn as a plain
    /// one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// What it does, in one sentence without words of the code.
    pub says: String,
    /// The notes that belong to it and to no part of it. Each is a path in
    /// the vault: a folder (`01-Core/git_ui`), a note
    /// (`01-Core/git/Repository.md`) or the start of a path
    /// (`01-Core/project/Git*`). The longest one that fits a note wins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    /// The way through the code, from what a person does to what happens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steps: Option<Steps>,
    /// Names of the features to look at next.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub close: Vec<String>,
    /// What the feature was called before an agent gave it this name. What a
    /// person wrote in its note goes with it at the next sync.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub name: String,
    pub says: String,
    #[serde(default)]
    pub members: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steps {
    /// `How A Commit Happens`.
    pub title: String,
    #[serde(default)]
    pub list: Vec<Step>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// What happens, in one sentence.
    pub does: String,
    /// Vault path of the note about the code that does it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// What that code adds, in one sentence.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub says: String,
}

/// Where the list of `vault` is.
pub fn features_file(vault: &Path) -> PathBuf {
    VaultMeta::dir(vault).join(FILE)
}

impl Features {
    /// The list of `vault`; `None` when it has none. A file that cannot be
    /// read is an error that says where: a person edits it by hand.
    pub fn load(vault: &Path) -> Result<Option<Self>> {
        let path = features_file(vault);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(Error::io(path, e)),
        };
        // An editor on Windows may put a mark before the text.
        let text = text.trim_start_matches('\u{feff}');
        // The version first: a newer list may hold what this one cannot read.
        #[derive(Deserialize)]
        struct Version {
            schema: u32,
        }
        if let Ok(version) = serde_json::from_str::<Version>(text)
            && version.schema > FEATURES_SCHEMA
        {
            return Err(Error::invalid(format!(
                "{FILE} was written by a newer CodeLore. Update CodeLore to read the list of features."
            )));
        }
        serde_json::from_str(text)
            .map(Some)
            .map_err(|e| Error::invalid(format!("{FILE} cannot be read: {e}")))
    }

    /// The file's text.
    pub fn to_text(&self) -> Result<String> {
        serde_json::to_string_pretty(self)
            .map(|text| text + "\n")
            .map_err(|e| Error::external("encoding the list of features", e))
    }

    /// Write the list whole under another name and put it in place.
    pub fn save(&self, vault: &Path) -> Result<()> {
        let path = features_file(vault);
        let dir = VaultMeta::dir(vault);
        std::fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        let draft = dir.join(format!(".{FILE}.{}.draft", std::process::id()));
        std::fs::write(&draft, self.to_text()?).map_err(|e| Error::io(&draft, e))?;
        std::fs::rename(&draft, &path).map_err(|e| {
            let _ = std::fs::remove_file(&draft);
            Error::io(&path, e)
        })
    }

    /// Hash of what the list says, without who wrote it and when.
    pub fn hash(&self) -> String {
        let says = (&self.project, &self.features, &self.behind);
        sha256_hex(serde_json::to_string(&says).unwrap_or_default())
    }

    /// Whether a person wrote the list or changed it since an agent did.
    pub fn edited(&self) -> bool {
        self.written.as_deref() != Some(self.hash().as_str())
    }

    /// Record the list as one CodeLore writes.
    pub fn mark_written(&mut self) {
        self.written = Some(self.hash());
    }

    /// The rules that name notes, in a list for each feature, each part and
    /// each part behind the scenes.
    pub fn members_mut(&mut self) -> impl Iterator<Item = &mut Vec<String>> {
        let features = self.features.iter_mut().flat_map(|feature| {
            std::iter::once(&mut feature.members)
                .chain(feature.parts.iter_mut().map(|part| &mut part.members))
        });
        features.chain(self.behind.iter_mut().map(|part| &mut part.members))
    }

    /// Those rules, to read.
    pub fn members(&self) -> impl Iterator<Item = &String> {
        let features = self.features.iter().flat_map(|feature| {
            let parts = feature.parts.iter().flat_map(|part| &part.members);
            feature.members.iter().chain(parts)
        });
        features.chain(self.behind.iter().flat_map(|part| &part.members))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Features {
        Features {
            features: vec![Feature {
                name: "Orders".into(),
                says: "Takes an order and keeps it.".into(),
                members: vec!["01-Core/engine".into()],
                ..Feature::default()
            }],
            ..Features::default()
        }
    }

    #[test]
    fn a_vault_without_the_file_has_no_list() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Features::load(dir.path()).unwrap(), None);
    }

    #[test]
    fn a_saved_list_is_read_again_and_knows_an_edit() {
        let dir = tempfile::tempdir().unwrap();
        let mut list = list();
        assert!(list.edited(), "nobody recorded it");
        list.mark_written();
        list.save(dir.path()).unwrap();
        let read = Features::load(dir.path()).unwrap().unwrap();
        assert_eq!(read, list);
        assert!(!read.edited());
        // Another way to set the same JSON is no edit; another word is one.
        let path = features_file(dir.path());
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("\u{feff}{}", text.replace('\n', "\r\n"))).unwrap();
        assert!(!Features::load(dir.path()).unwrap().unwrap().edited());
        std::fs::write(&path, text.replace("Orders", "Trading")).unwrap();
        assert!(Features::load(dir.path()).unwrap().unwrap().edited());
    }

    #[test]
    fn a_file_that_cannot_be_read_says_why() {
        let dir = tempfile::tempdir().unwrap();
        list().save(dir.path()).unwrap();
        let path = features_file(dir.path());
        std::fs::write(&path, "{ \"schema\": 1,\n  \"features\": [,] }").unwrap();
        let error = Features::load(dir.path()).unwrap_err().to_string();
        assert!(error.contains("features.json cannot be read"), "{error}");
        assert!(error.contains("line 2"), "{error}");
        std::fs::write(&path, "{ \"schema\": 2, \"features\": {} }").unwrap();
        let error = Features::load(dir.path()).unwrap_err().to_string();
        assert!(error.contains("newer CodeLore"), "{error}");
    }
}
