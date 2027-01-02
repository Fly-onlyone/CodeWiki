//! Obsidian vault model for CodeLore: notes, manifest, name registry, linter,
//! lifecycle and proposals.

pub mod explanation;
pub mod features;
pub mod lifecycle;
pub mod lint;
pub mod manifest;
pub mod migrate;
pub mod note;
pub mod proposal;
pub mod registry;

pub use explanation::{Woven, extract, rename_links, unlink_dead, weave};
pub use features::{Feature, Features, Part, Step, Steps};
pub use lifecycle::{Action, NoteState};
pub use lint::{Issue, Mode, Severity, link_resolution_rate, lint};
pub use manifest::{Explained, Gone, Manifest, NoteEntry, Origin, SourceRef, VaultMeta, body_hash};
pub use note::{
    GOTCHAS_SECTION, Note, NoteKind, Section, TESTED_BY_SECTION, TESTS_SECTION,
    WHAT_IT_DOES_SECTION, WikiLink,
};
pub use proposal::{Held, Inferred, Offer, Proposal, ProposalKind, ProposalStatus, Retired};
pub use registry::{Registry, RegistryEntry, sanitize_name};
