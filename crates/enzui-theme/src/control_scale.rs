//! Touch scale for interactive controls: one factor on the heights of buttons, fields, view
//! switchers / segmented controls, toolbar buttons, menu items and list rows, so a touch screen
//! (a phone) gets finger-sized targets from the theme alone (`sizing.control_scale` in the theme
//! file) while the type ramp stays where the text scale puts it. 1.0 (the default) is the desktop
//! geometry, unchanged.
//!
//! A floor goes with it: `sizing.min_control_height` (logical px, 0 = none) lifts every scaled
//! control height to at least that, the way iOS (44 pt) and Android (48 dp) set a minimum touch
//! target, so the small tiers (a 26 px segmented control) reach a finger without the large ones
//! growing past it.
//!
//! The theme integration [`publish`]es the theme's factor when it loads or changes, like the text
//! scale; widgets read it through [`control_px`].

use std::sync::atomic::{AtomicU32, Ordering};

/// Smallest accepted factor
pub const MIN_FACTOR: f32 = 0.75;
/// Largest accepted factor
pub const MAX_FACTOR: f32 = 2.0;

static PUBLISHED: AtomicU32 = AtomicU32::new(0);
static MIN_HEIGHT: AtomicU32 = AtomicU32::new(0);

/// Largest accepted minimum control height
pub const MAX_MIN_HEIGHT: f32 = 96.0;

/// Make `px` the process-wide minimum control height (clamped to 0..=[`MAX_MIN_HEIGHT`];
/// non-finite means none). Returns whether it changed.
pub fn publish_min_height(px: f32) -> bool {
    let px = if px.is_finite() { px.clamp(0.0, MAX_MIN_HEIGHT) } else { 0.0 };
    MIN_HEIGHT.swap(px.to_bits(), Ordering::Relaxed) != px.to_bits()
}

/// The published minimum control height (0 = none)
#[must_use]
pub fn min_height() -> f32 {
    f32::from_bits(MIN_HEIGHT.load(Ordering::Relaxed))
}

/// Make `factor` the process-wide control scale (clamped; non-finite means 1.0). Returns whether
/// it changed.
pub fn publish(factor: f32) -> bool {
    let factor = if factor.is_finite() { factor.clamp(MIN_FACTOR, MAX_FACTOR) } else { 1.0 };
    PUBLISHED.swap(factor.to_bits(), Ordering::Relaxed) != factor.to_bits()
}

/// The published control scale (1.0 before anything was published)
#[must_use]
pub fn factor() -> f32 {
    match PUBLISHED.load(Ordering::Relaxed) {
        0 => 1.0,
        bits => f32::from_bits(bits),
    }
}

/// `px` (an interactive control's height or hit size) at the published control scale, lifted to
/// the published minimum height
#[must_use]
pub fn control_px(px: f32) -> f32 {
    if px <= 0.0 {
        return px;
    }
    (px * factor()).max(min_height())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_then_floor() {
        publish(1.5);
        publish_min_height(44.0);
        assert_eq!(control_px(20.0), 44.0);
        assert_eq!(control_px(40.0), 60.0);
        assert_eq!(control_px(0.0), 0.0);
        publish(1.0);
        publish_min_height(0.0);
        assert_eq!(control_px(26.0), 26.0);
    }
}
