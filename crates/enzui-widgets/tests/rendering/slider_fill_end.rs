//! The slider fill ends at the thumb's trailing outline, never beside it.
//!
//! The thumb is painted fully transparent so the fill shows as it would
//! through a translucent thumb. A fill that stopped at the thumb's centre left
//! its rounded cap visible beside the thumb and a notch at the thumb's corners.
//! Under an opaque thumb the fill stays clear of the thumb's outline.

use crate::corner_probe::{PIN, is_pin, phys_scaled, render_scaled};
use enzui_core::placement::Direction;
use enzui_widgets::slider::{SliderTokens, enz_slider};
use iced::widget::container;
use iced::{Color, Element};

const W: u32 = 240;
const H: u32 = 240;
/// The slider's start inset inside the render target.
const INSET: f32 = 20.0;
const TRAVEL_LEN: f32 = 200.0;
/// Pixels this close to the expected outline are anti-aliased either way.
const EDGE_SLACK: f32 = 1.0;

fn fill_only_tokens() -> SliderTokens {
    let clear = Color::TRANSPARENT;
    SliderTokens {
        track: clear,
        track_border: clear,
        track_border_width: Some(0.0),
        fill: PIN,
        fill_hover: PIN,
        thumb: clear,
        thumb_border: clear,
        thumb_border_width: Some(0.0),
        thumb_shadow: clear,
        thumb_dragging: clear,
        ..SliderTokens::dark()
    }
}

#[derive(Clone, Copy)]
struct Specimen {
    value: f32,
    track: f32,
    thumb_along: f32,
    thumb_across: f32,
    vertical: bool,
    direction: Direction,
}

impl Specimen {
    const fn pill(value: f32) -> Self {
        Self {
            value,
            track: 20.0,
            thumb_along: 20.0,
            thumb_across: 20.0,
            vertical: false,
            direction: Direction::LeftToRight,
        }
    }

    fn element(self, tokens: SliderTokens) -> Element<'static, ()> {
        let (tw, th) = if self.vertical {
            (self.thumb_across, self.thumb_along)
        } else {
            (self.thumb_along, self.thumb_across)
        };
        let mut slider = enz_slider(0.0..=100.0, self.value, |_| ())
            .track_height(self.track)
            .thumb_width(tw)
            .thumb_height(th)
            .step_marks(false)
            .direction(self.direction)
            .tokens(tokens);
        if self.vertical {
            slider = slider.vertical().length(TRAVEL_LEN);
        }
        let inner = container(slider.into_element()).padding(INSET);
        if self.vertical {
            inner.into()
        } else {
            inner.width(INSET * 2.0 + TRAVEL_LEN).into()
        }
    }

    /// The thumb's leading and trailing along-axis edges, in logical pixels,
    /// measured from the fill's minimum end.
    fn thumb_span(self) -> (f32, f32) {
        let start = (TRAVEL_LEN - self.thumb_along) * self.value / 100.0;
        (start, start + self.thumb_along)
    }
}

/// Logical (along, across) of a physical pixel's centre, with `along`
/// measured from the fill's minimum end and `across` from the track's middle.
fn local(s: Specimen, scale: f32, x: u32, y: u32, middle: f32) -> (f32, f32) {
    let (lx, ly) = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
    if s.vertical {
        (INSET + TRAVEL_LEN - ly, lx - middle)
    } else if s.direction == Direction::RightToLeft {
        (INSET + TRAVEL_LEN - lx, ly - middle)
    } else {
        (lx - INSET, ly - middle)
    }
}

/// Signed distance to a capsule-ended bar of half-thickness `r` from
/// `along = 0` to `end`.
fn capsule_distance(along: f32, across: f32, end: f32, r: f32) -> f32 {
    let centre = along.clamp(r, (end - r).max(r));
    ((along - centre).powi(2) + across.powi(2)).sqrt() - r
}

fn rendered(s: Specimen, tokens: SliderTokens, scale: f32) -> (Vec<u8>, u32, u32, f32) {
    let buf = render_scaled(s.element(tokens), W, H, scale);
    let (pw, ph) = (phys_scaled(W, scale), phys_scaled(H, scale));
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for y in 0..ph {
        for x in 0..pw {
            if is_pin(&buf, pw, x, y) {
                let c = if s.vertical { x } else { y } as f32;
                lo = lo.min(c);
                hi = hi.max(c);
            }
        }
    }
    assert!(lo <= hi, "the slider painted no fill");
    (buf, pw, ph, (lo + hi + 1.0) / 2.0 / scale)
}

/// Every pixel clearly inside the outline `distance` measures must be fill
/// and every pixel clearly outside it must not be.
fn assert_fill_matches(s: Specimen, scale: f32, label: &str, distance: impl Fn(f32, f32) -> f32) {
    let (buf, pw, ph, middle) = rendered(s, fill_only_tokens(), scale);
    let (mut missing, mut extra) = (0, 0);
    for y in 0..ph {
        for x in 0..pw {
            let (along, across) = local(s, scale, x, y, middle);
            let d = distance(along, across);
            let pin = is_pin(&buf, pw, x, y);
            if d < -EDGE_SLACK && !pin {
                missing += 1;
            } else if d > EDGE_SLACK && pin {
                extra += 1;
            }
        }
    }
    assert!(
        missing == 0 && extra == 0,
        "{label} at {scale}x: {missing} fill pixels missing, {extra} outside the expected outline"
    );
}

/// A thumb as thick as the track: the fill and the thumb's circle end as one
/// capsule, at every value, scale, direction and orientation.
#[test]
fn a_track_thick_thumb_covers_the_fill_end_exactly() {
    for scale in [1.0, 1.5, 2.0] {
        for value in [0.0, 37.0, 100.0] {
            for (vertical, direction) in [
                (false, Direction::LeftToRight),
                (false, Direction::RightToLeft),
                (true, Direction::LeftToRight),
            ] {
                let s = Specimen {
                    vertical,
                    direction,
                    ..Specimen::pill(value)
                };
                let (_, trailing) = s.thumb_span();
                let label = format!("value {value}, vertical {vertical}, {direction:?}");
                assert_fill_matches(s, scale, &label, |along, across| {
                    capsule_distance(along, across, trailing, s.track / 2.0)
                });
            }
        }
    }
}

/// A capsule thumb over a thinner rail: the fill reaches the thumb's trailing
/// edge and stays inside its outline past the thumb's leading edge.
#[test]
fn a_thin_fill_ends_at_the_capsule_thumbs_trailing_edge() {
    for scale in [1.0, 1.5, 2.0] {
        let s = Specimen {
            track: 6.0,
            thumb_along: 28.0,
            thumb_across: 18.0,
            ..Specimen::pill(50.0)
        };
        let (_, trailing) = s.thumb_span();
        assert_fill_matches(s, scale, "capsule thumb", |along, across| {
            capsule_distance(along, across, trailing, s.track / 2.0)
        });
    }
}

/// An opaque thumb hides the fill's end: the fill does not tint the
/// anti-aliased ring on the thumb's trailing side.
#[test]
fn an_opaque_thumbs_trailing_outline_shows_no_fill() {
    let tokens = SliderTokens {
        thumb: Color::WHITE,
        thumb_dragging: Color::WHITE,
        ..fill_only_tokens()
    };
    for scale in [1.0, 1.5, 2.0] {
        for s in [
            Specimen::pill(37.0),
            Specimen {
                track: 6.0,
                thumb_along: 28.0,
                thumb_across: 18.0,
                ..Specimen::pill(37.0)
            },
        ] {
            // A white thumb over the fill's magenta; red and blue stay level
            // with green unless magenta shows through.
            let (buf, pw, ph, middle) = rendered(s, tokens, scale);
            let (_, trailing) = s.thumb_span();
            let mut worst = 0;
            for y in 0..ph {
                for x in 0..pw {
                    let (along, _) = local(s, scale, x, y, middle);
                    if along > trailing - s.thumb_along * 0.15 {
                        let i = ((y * pw + x) * 4) as usize;
                        let tint = i32::from(buf[i].min(buf[i + 2])) - i32::from(buf[i + 1]);
                        worst = worst.max(tint);
                    }
                }
            }
            assert!(
                worst < 32,
                "track {} at {scale}x: the fill tints the thumb's trailing outline by {worst}",
                s.track
            );
        }
    }
}
