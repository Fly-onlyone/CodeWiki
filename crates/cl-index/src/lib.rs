//! SQLite index for CodeLore.
//!
//! The index is a cache: everything in it can be rebuilt from the repository
//! and the vault. It is safe to delete at any time.

mod features;
mod schema;
mod search;
mod store;
mod vectors;

pub use features::{FeatureFacts, FeatureNote, FeatureRow};
pub use search::{Document, Hit, PINNED_TIERS};
pub use store::{Index, NodeMetrics};
pub use vectors::VectorRow;
