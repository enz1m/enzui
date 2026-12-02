//! A finger on the day/week grid: a vertical drag scrolls it and flings on,
//! a tap activates what it lands on, and a long press drags like the mouse.

use std::time::Duration;

use enzui_core::schedule::EventId;
use enzui_widgets::schedule::{ScheduleBlock, ScheduleColumn, ScheduleEvent, enz_schedule};
use iced::time::Instant;
use iced::{Element, Event, Length, Point, window};
use iced_test::Simulator;

fn finger(event: fn(iced::touch::Finger, Point) -> iced::touch::Event, x: f32, y: f32) -> Event {
    Event::Touch(event(iced::touch::Finger(1), Point::new(x, y)))
}

fn pressed(id: iced::touch::Finger, position: Point) -> iced::touch::Event {
    iced::touch::Event::FingerPressed { id, position }
}

fn moved(id: iced::touch::Finger, position: Point) -> iced::touch::Event {
    iced::touch::Event::FingerMoved { id, position }
}

fn lifted(id: iced::touch::Finger, position: Point) -> iced::touch::Event {
    iced::touch::Event::FingerLifted { id, position }
}

fn redraw(at: Instant) -> Event {
    Event::Window(window::Event::RedrawRequested(at))
}

/// One day scrolled to its top, with one event from 01:00 to 02:00.
fn day() -> Element<'static, ScheduleEvent> {
    enz_schedule(
        vec![ScheduleColumn::new("Mon", "1")],
        vec![ScheduleBlock::timed(EventId(7), 0, 60, 120)],
        |event| event,
    )
    .width(Length::Fixed(400.0))
    .height(Length::Fixed(400.0))
    .into()
}

fn simulator() -> Simulator<'static, ScheduleEvent> {
    let mut ui = Simulator::new(day());
    ui.point_at(Point::new(-10.0, -10.0));
    let _ = ui.simulate([redraw(Instant::now())]);
    ui
}

fn last_scroll(messages: &[ScheduleEvent]) -> Option<f32> {
    messages.iter().rev().find_map(|message| match message {
        ScheduleEvent::Scrolled(offset) => Some(*offset),
        _ => None,
    })
}

fn activations(messages: &[ScheduleEvent]) -> usize {
    messages
        .iter()
        .filter(|message| {
            matches!(
                message,
                ScheduleEvent::SlotActivated { .. }
                    | ScheduleEvent::BlockActivated { .. }
                    | ScheduleEvent::Previewing(_)
                    | ScheduleEvent::Proposal(_)
            )
        })
        .count()
}

#[test]
fn a_finger_dragged_up_scrolls_the_grid_without_activating_it() {
    let mut ui = simulator();
    let mut events = vec![finger(pressed, 200.0, 350.0)];
    for k in 1..=8 {
        events.push(finger(moved, 200.0, 350.0 - 20.0 * k as f32));
    }
    events.push(finger(lifted, 200.0, 190.0));
    let _ = ui.simulate(events);
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(activations(&messages), 0, "{messages:?}");
    // The scroll follows the finger from the slop on.
    let offset = last_scroll(&messages).expect("the grid scrolls");
    assert!((140.0..=160.0).contains(&offset), "{messages:?}");
}

#[test]
fn a_quick_swipe_keeps_scrolling_after_the_finger_lifts() {
    let mut ui = simulator();
    let _ = ui.simulate([finger(pressed, 200.0, 350.0)]);
    for k in 1..=8 {
        std::thread::sleep(Duration::from_millis(10));
        let _ = ui.simulate([finger(moved, 200.0, 350.0 - 20.0 * k as f32)]);
    }
    let _ = ui.simulate([finger(lifted, 200.0, 190.0)]);
    let lifted = Instant::now();
    let _ = ui.simulate((1..=60).map(|frame| redraw(lifted + Duration::from_millis(frame * 16))));
    let messages: Vec<_> = ui.into_messages().collect();
    let offset = last_scroll(&messages).expect("the grid scrolls");
    assert!(offset > 300.0, "the fling carried the grid on to {offset}");
}

#[test]
fn a_tap_on_an_empty_slot_activates_it() {
    let mut ui = simulator();
    let _ = ui.simulate([finger(pressed, 300.0, 350.0), finger(lifted, 300.0, 350.0)]);
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, ScheduleEvent::SlotActivated { column: 0, .. })),
        "{messages:?}"
    );
    assert_eq!(last_scroll(&messages), None);
}

#[test]
fn a_long_press_then_a_drag_creates_a_range_instead_of_scrolling() {
    let mut ui = simulator();
    let start = Instant::now();
    let _ = ui.simulate([finger(pressed, 300.0, 250.0)]);
    let _ = ui.simulate([redraw(start + Duration::from_millis(450))]);
    let mut events = Vec::new();
    for k in 1..=6 {
        events.push(finger(moved, 300.0, 250.0 + 20.0 * k as f32));
    }
    events.push(finger(lifted, 300.0, 370.0));
    let _ = ui.simulate(events);
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(last_scroll(&messages), None, "{messages:?}");
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, ScheduleEvent::Previewing(_))),
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|message| matches!(message, ScheduleEvent::Proposal(_))),
        "{messages:?}"
    );
}

fn lost(id: iced::touch::Finger, position: Point) -> iced::touch::Event {
    iced::touch::Event::FingerLost { id, position }
}

#[test]
fn a_cancelled_long_press_drag_proposes_nothing() {
    let mut ui = simulator();
    let start = Instant::now();
    let _ = ui.simulate([finger(pressed, 300.0, 250.0)]);
    let _ = ui.simulate([redraw(start + Duration::from_millis(450))]);
    let mut events = Vec::new();
    for k in 1..=6 {
        events.push(finger(moved, 300.0, 250.0 + 20.0 * k as f32));
    }
    events.push(finger(lost, 300.0, 370.0));
    let _ = ui.simulate(events);
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(
        !messages.iter().any(|message| matches!(
            message,
            ScheduleEvent::Proposal(_)
                | ScheduleEvent::SlotActivated { .. }
                | ScheduleEvent::BlockActivated { .. }
        )),
        "{messages:?}"
    );
}

#[test]
fn a_cancelled_long_press_activates_nothing() {
    let mut ui = simulator();
    let start = Instant::now();
    let _ = ui.simulate([finger(pressed, 300.0, 250.0)]);
    let _ = ui.simulate([redraw(start + Duration::from_millis(450))]);
    let _ = ui.simulate([finger(lost, 300.0, 250.0)]);
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(activations(&messages), 0, "{messages:?}");
}
