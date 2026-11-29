//! The factor every motion is stretched by.
//!
//! Set `CODEWIKI_MOTION_SCALE` to a number above 1 to stretch every motion by
//! that factor. A window capture can then catch an animation half way. The
//! zoom indicator holds by it too, so it stands apart from `motion`, which
//! draws in the zoomed unit.

use std::sync::OnceLock;
use std::time::Duration;

/// The factor every motion is stretched by; 1 unless
/// `CODEWIKI_MOTION_SCALE` says otherwise.
pub fn scale() -> f32 {
    static SCALE: OnceLock<f32> = OnceLock::new();
    *SCALE.get_or_init(|| parse_scale(std::env::var("CODEWIKI_MOTION_SCALE").ok().as_deref()))
}

fn parse_scale(value: Option<&str>) -> f32 {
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
