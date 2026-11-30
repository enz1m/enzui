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
//! A touch target can be larger than what is drawn: `sizing.min_control_visual_height` (logical px,
//! 0 = the same as the target) is the height a control floored by the minimum draws its fill at,
//! centred in its larger target — Material's 40 dp button in a 48 dp touch target, its 40 dp icon
//! button circle in a 48 dp square. Widgets read it through [`visual_px`].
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
static MIN_VISUAL: AtomicU32 = AtomicU32::new(0);
static FLOATING_NAV: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Publish the theme's `sizing.bottom_nav_floating` (≥ 0.5: a floating bottom bar). Returns
/// whether it changed.
pub fn publish_floating_nav(value: f32) -> bool {
    let on = value.is_finite() && value >= 0.5;
    FLOATING_NAV.swap(on, Ordering::Relaxed) != on
}

/// The theme asks for a floating bottom navigation bar (a phone's glass pill)
pub fn floating_nav() -> bool {
    FLOATING_NAV.load(Ordering::Relaxed)
}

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

/// Make `px` the process-wide visual height of a control floored by the minimum control height
/// (clamped to 0..=[`MAX_MIN_HEIGHT`]; 0 or non-finite: drawn as tall as its target). Returns
/// whether it changed.
pub fn publish_min_visual(px: f32) -> bool {
    let px = if px.is_finite() { px.clamp(0.0, MAX_MIN_HEIGHT) } else { 0.0 };
    MIN_VISUAL.swap(px.to_bits(), Ordering::Relaxed) != px.to_bits()
}

/// The published visual height of a floored control (0 = as tall as its target)
#[must_use]
pub fn min_visual() -> f32 {
    f32::from_bits(MIN_VISUAL.load(Ordering::Relaxed))
}

/// The height a control whose target is `hit_px` tall (from [`control_px`]) draws its fill at:
/// a control the minimum lifted (`hit_px` at the floor) draws at the visual height when one is
/// published and smaller; a control that is naturally taller draws as tall as it is.
#[must_use]
pub fn visual_px(hit_px: f32) -> f32 {
    let visual = min_visual();
    let floor = min_height();
    if visual <= 0.0 || floor <= 0.0 || hit_px > floor + 0.5 || visual >= hit_px {
        return hit_px;
    }
    visual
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

        // floored controls draw at the visual height (one test: these are process-wide values,
        // and tests run in parallel)
        publish(1.15);
        publish_min_height(48.0);
        publish_min_visual(40.0);
        // a 24 px button: lifted to the 48 px target, drawn 40 tall
        assert_eq!(control_px(24.0), 48.0);
        assert_eq!(visual_px(control_px(24.0)), 40.0);
        // a 50 px control isn't floored: drawn as tall as it is
        assert_eq!(visual_px(control_px(50.0)), control_px(50.0));
        // no visual height: as tall as the target
        publish_min_visual(0.0);
        assert_eq!(visual_px(48.0), 48.0);
        publish(1.0);
        publish_min_height(0.0);
    }
}
