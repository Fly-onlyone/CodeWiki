//! Concept selection and wiki generation pipeline for CodeLore.

pub mod agentdocs;
pub mod analyze;
pub mod backstage;
pub mod briefing;
pub mod ci;
mod commands;
pub mod contracts;
pub mod coverage;
pub mod decisions;
pub mod doctext;
pub mod explanations;
pub mod features;
pub mod filemap;
pub mod generate;
pub mod git;
pub mod gitintel;
mod gone;
pub mod health;
mod level;
pub mod manifests;
mod opening;
pub mod plan;
pub mod pm;
pub mod query;
pub mod refactor;
pub mod render;
mod rustscan;
pub mod security;
pub mod semantic;
pub mod service;
pub mod suites;
pub mod testmap;
pub mod units;
mod words;
mod workflows;
pub mod zones;

/// Items a list names before it counts the rest: a list in a note, and the
/// nearest test files of the test map.
pub(crate) const MAX_LISTED: usize = 8;

pub use analyze::{analyze, dependency_graph};
pub use generate::{
    KeptGone, LintRuleCount, Moved, Report, TEMPLATE_VERSION, generate, generate_with,
};
pub use plan::{Plan, Planned, Repo, Subject};
