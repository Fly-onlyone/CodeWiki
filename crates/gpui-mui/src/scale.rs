//! The size factor every component is drawn at: the host's zoom.
//!
//! GPUI cannot change a window's scale, so a host that zooms does it by
//! hand. A size written as an `f32` in this crate is in design units, and
//! [`px`] is the one way to turn it into GPUI's pixels: it multiplies by the
//! factor the host set with [`set_scale`], 1 until then. A pixel value turned
//! back into a number (`width / px(1.)`) is then in design units too.

// This module turns design units into GPUI's pixels, with GPUI's `px`.
#![allow(clippy::disallowed_methods)]

use std::cell::Cell;

use gpui_kit::Pixels;

thread_local! {
    /// The factor. Thread-local because only the main thread draws; each
    /// test runs on a thread of its own and sees 1.
    static FACTOR: Cell<f32> = const { Cell::new(1.0) };
}

/// The factor in effect, 1 at 100%.
pub fn factor() -> f32 {
    FACTOR.with(Cell::get)
}

/// Draw at `factor` from now on, on this thread: 1.5 draws every size half as
/// large again.
pub fn set_scale(factor: f32) {
    FACTOR.with(|cell| cell.set(factor));
}

/// `n` design units in GPUI's pixels, at the current factor.
#[inline]
pub fn px(n: f32) -> Pixels {
    gpui_kit::px(n * factor())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn px_follows_the_factor() {
        assert_eq!(factor(), 1.0);
        assert_eq!(px(10.0), gpui_kit::px(10.0));
        set_scale(1.5);
        assert_eq!(px(10.0), gpui_kit::px(15.0));
        assert!((px(437.0) / px(1.0) - 437.0).abs() < 1e-3);
        set_scale(1.0);
    }
}
