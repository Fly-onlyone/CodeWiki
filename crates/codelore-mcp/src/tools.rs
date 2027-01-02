//! The tools of the bridge, in groups. Each group is one `#[tool_router]`
//! block of [`crate::bridge::Bridge`]; `crate::server` adds them together.

mod code;
mod features;
mod notes;
mod projects;
mod quality;
pub(crate) mod review;
