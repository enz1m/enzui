//! Keeps a quick second tap from reaching what a closing surface uncovers.
//!
//! A dialog, sheet or menu closes on the first tap of a double tap. The second
//! lands on the page behind it, on a control the finger never aimed at. Open
//! surfaces note their taps here, their owner tells when one closed, and the
//! page drops a touch that repeats the closing tap. Taps elsewhere, later taps
//! and the mouse are not affected.

use iced::time::{Duration, Instant};
use iced::{Event, Point, touch};
use std::cell::Cell;

const REPEAT: Duration = Duration::from_millis(300);
const REACH: f32 = 48.0;

#[derive(Clone, Copy)]
struct Tap {
    at: Instant,
    position: Point,
}

impl Tap {
    fn is_repeated_by(self, position: Point, now: Instant) -> bool {
        now.saturating_duration_since(self.at) < REPEAT && self.position.distance(position) <= REACH
    }
}

thread_local! {
    static LAST: Cell<Option<Tap>> = const { Cell::new(None) };
    static CLOSED_BY: Cell<Option<Tap>> = const { Cell::new(None) };
}

/// Called by an open surface for every event it is given.
pub(crate) fn note(event: &Event) {
    if let Event::Touch(touch::Event::FingerLifted { position, .. }) = event {
        LAST.set(Some(Tap {
            at: Instant::now(),
            position: *position,
        }));
    }
}

/// Called when a surface has closed, whatever closed it.
pub(crate) fn closed() {
    CLOSED_BY.set(LAST.take().or(CLOSED_BY.get()));
}

/// Whether the event is a touch repeating the tap that closed a surface.
pub(crate) fn drops(event: &Event) -> bool {
    let Event::Touch(touch::Event::FingerPressed { position, .. }) = event else {
        return false;
    };
    CLOSED_BY
        .get()
        .is_some_and(|tap| tap.is_repeated_by(*position, Instant::now()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(x: f32) -> Event {
        Event::Touch(touch::Event::FingerPressed {
            id: touch::Finger(0),
            position: Point::new(x, 50.0),
        })
    }

    #[test]
    fn only_a_repeat_of_the_closing_tap_is_dropped() {
        note(&Event::Touch(touch::Event::FingerLifted {
            id: touch::Finger(0),
            position: Point::new(100.0, 50.0),
        }));
        assert!(!drops(&press(100.0)), "the surface is still open");
        closed();
        assert!(drops(&press(110.0)));
        assert!(!drops(&press(200.0)), "a tap elsewhere counts at once");
        closed(); // later frames of the exit
        assert!(drops(&press(100.0)));
        let tap = Tap {
            at: Instant::now(),
            position: Point::ORIGIN,
        };
        assert!(!tap.is_repeated_by(Point::ORIGIN, tap.at + REPEAT));
    }
}
