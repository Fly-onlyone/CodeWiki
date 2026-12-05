//! The factor every motion is stretched by.
//!
//! A host calls [`set`] with a number above 1 to stretch every motion by
//! that factor. A window capture can then catch an animation half way. The
//! host's timers can hold by it too, so it stands apart from `motion`, which
//! draws in the zoomed unit.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// The factor every motion is stretched by; 1 unless the host [`set`] it.
pub fn scale() -> f32 {
    SCALE.get()
}

/// A factor kept as its bits in an atomic.
struct Factor(AtomicU32);

impl Factor {
    /// 1.0, the bits `0x3f80_0000`.
    const fn new() -> Self {
        Self(AtomicU32::new(0x3f80_0000))
    }

    fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    /// Keeps `factor` when it is finite and at least 1; otherwise stores 1.
    fn set(&self, factor: f32) {
        let factor = Some(factor).filter(|factor| factor.is_finite() && *factor >= 1.0);
        self.0
            .store(factor.unwrap_or(1.0).to_bits(), Ordering::Relaxed);
    }
}

/// The factor behind [`scale`], 1.0 at start.
static SCALE: Factor = Factor::new();

/// Stretch every motion by `factor`; one [`parse_scale`] would refuse is 1.
pub fn set(factor: f32) {
    SCALE.set(factor);
}

/// The factor a text names, such as a host's environment variable.
pub fn parse_scale(value: Option<&str>) -> f32 {
    value
        .and_then(|text| text.trim().parse::<f32>().ok())
        .filter(|factor| factor.is_finite() && *factor >= 1.0)
        .unwrap_or(1.0)
}

/// `duration` stretched by [`scale`].
pub fn scaled(duration: Duration) -> Duration {
    duration.mul_f32(scale())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_factor_starts_at_one_and_keeps_what_it_is_given() {
        let factor = Factor::new();
        assert_eq!(factor.get(), 1.0);
        factor.set(2.5);
        assert_eq!(factor.get(), 2.5);
        factor.set(1.0);
        assert_eq!(factor.get(), 1.0);
    }

    #[test]
    fn a_factor_refuses_what_would_speed_motion_up() {
        let factor = Factor::new();
        for bad in [0.5, 0.0, -3.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            factor.set(4.0);
            factor.set(bad);
            assert_eq!(factor.get(), 1.0, "{bad}");
        }
    }

    #[test]
    fn the_scale_is_read_strictly() {
        assert_eq!(parse_scale(None), 1.0);
        assert_eq!(parse_scale(Some("10")), 10.0);
        assert_eq!(parse_scale(Some(" 2.5 ")), 2.5);
        // Motion is never sped up, and nonsense is ignored.
        for bad in ["0.5", "0", "-3", "fast", "", "inf", "NaN"] {
            assert_eq!(parse_scale(Some(bad)), 1.0, "{bad}");
        }
    }
}
