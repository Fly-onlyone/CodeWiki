//! Components drawn to Material UI's measurements.
//!
//! GPUI is native, so Material UI itself cannot be used. Each component
//! here follows the anatomy, sizes and behaviour of its namesake in Material
//! UI 9.6.0, with the changes the TradingAgent theme makes to it, and the
//! springs are Motion 15.0.1's kind. Colors come from the active gpui-kit
//! theme.
//!
//! Three things GPUI cannot do shape the result: it cannot scale an element,
//! blur what is behind one, or space letters apart.
//!
//! An unofficial port, not affiliated with Material UI or Motion. A host
//! serves the icons with [`Assets`], sets its zoom with [`scale::set_scale`]
//! and lends its own look through [`Host`].

#![forbid(unsafe_code)]

pub mod autocomplete;
pub mod base;
pub mod button;
pub mod checkbox;
pub mod contrast;
pub mod feedback;
pub mod host;
pub mod icons;
pub mod interaction;
pub mod list;
pub mod menu;
pub mod motion;
pub mod motion_scale;
pub mod ripple;
pub mod scale;
pub mod select;
pub mod snackbar;
pub mod surfaces;
pub mod switch;
pub mod tabs;
pub mod text_field;
// A table copied whole from MUI; not every entry has a user.
#[allow(dead_code)]
pub mod tokens;

pub use host::Host;
pub use icons::{Assets, Glyph};
