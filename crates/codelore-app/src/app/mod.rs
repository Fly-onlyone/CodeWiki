//! The app's view, `AppView`, by part: each file holds one group of its
//! methods.

mod commands;
mod connect;
mod details;
mod diagram_draw;
mod diagram_viewer;
mod editing;
mod features;
mod find_card;
mod graph_view;
mod init;
mod menus;
mod navigate;
mod notify;
mod page;
mod render;
mod repos;
mod search;
mod sidebar;
mod sidebar_list;
mod tabs;
mod toolbar;
mod tray_status;
mod updates;

#[cfg(test)]
mod tests;

pub(crate) use connect::Runs;
pub(crate) use diagram_draw::*;
pub(crate) use features::SWITCH_GAP;
#[cfg(test)]
pub(crate) use find_card::{current_find_wash, other_find_wash};
pub(crate) use menus::*;
pub(crate) use render::*;
pub(crate) use repos::*;
pub(crate) use sidebar_list::FocusedRow;
pub(crate) use tabs::*;
