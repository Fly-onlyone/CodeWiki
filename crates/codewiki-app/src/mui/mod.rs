//! Components drawn to Material UI's measurements.
//!
//! The app is native, so Material UI itself cannot be used. Each component
//! here follows the anatomy, sizes and behaviour of its MUI 6 namesake, with
//! the changes the TradingAgent theme makes to it. Colors come from the
//! active CodeWiki theme.
//!
//! Three things GPUI cannot do shape the result: it cannot scale an element,
//! blur what is behind one, or space letters apart.

pub mod autocomplete;
pub mod base;
pub mod button;
pub mod checkbox;
pub mod feedback;
pub mod interaction;
pub mod list;
pub mod menu;
pub mod motion;
pub mod motion_scale;
pub mod ripple;
pub mod select;
pub mod snackbar;
pub mod surfaces;
pub mod switch;
pub mod tabs;
pub mod text_field;
// A table copied whole from MUI; not every entry has a user.
#[allow(dead_code)]
pub mod tokens;
