//! A finger on the terminal: a vertical drag scrolls like the wheel and
//! flings on, a tap clicks, and a long press drags the left button.

#![allow(
    missing_docs,
    unreachable_pub,
    clippy::missing_panics_doc,
    clippy::panic,
    clippy::unwrap_used,
    clippy::missing_assert_message,
    reason = "a test crate reports by panicking, and none of it is public API"
)]

use std::time::Duration;

use enzui_terminal::{Cell, MouseAction, Rgba, TerminalEvent, TerminalScreen, enz_terminal};
use iced::advanced::renderer::Headless as _;
use iced::time::Instant;
use iced::{Event, Point, mouse, touch, window};
use iced_test::core::{shell, window::Headless};
use iced_test::runtime::user_interface::{Cache, UserInterface};

const WHITE: Rgba = Rgba::rgb(255, 255, 255);

struct Host<'a> {
    ui: UserInterface<'a, TerminalEvent, iced::Theme, iced::Renderer>,
    renderer: iced::Renderer,
    bus: shell::Bus<TerminalEvent>,
}

impl<'a> Host<'a> {
    fn new(screen: &'a TerminalScreen, native_selection: bool) -> Self {
        let mut renderer = iced_test::futures::futures::executor::block_on(iced::Renderer::new(
            iced::advanced::renderer::Settings::default(),
            Some("tiny-skia"),
        ))
        .expect("the software renderer is always available");
        let element: iced::Element<'_, TerminalEvent> = enz_terminal(screen)
            .height(200)
            .native_selection(native_selection)
            .on_event(|event| event)
            .into();
        let ui = UserInterface::build(
            element,
            iced::Size::new(400.0, 200.0),
            Cache::default(),
            &mut renderer,
        );
        let mut host = Self {
            ui,
            renderer,
            bus: shell::Bus::default(),
        };
        host.redraw(Instant::now());
        let _ = host.events();
        host
    }

    fn send(&mut self, event: Event, at: Point) {
        let _ = self.ui.update(
            &Headless,
            &shell::Waker::noop(),
            &[event],
            mouse::Cursor::Available(at),
            &mut self.renderer,
            &mut self.bus,
        );
    }

    fn redraw(&mut self, now: Instant) {
        self.send(
            Event::Window(window::Event::RedrawRequested(now)),
            Point::new(5.0, 5.0),
        );
    }

    fn finger(&mut self, event: fn(touch::Finger, Point) -> touch::Event, at: Point) {
        self.send(Event::Touch(event(touch::Finger(1), at)), at);
    }

    fn events(&mut self) -> Vec<TerminalEvent> {
        self.bus
            .drain_messages()
            .filter(|event| !matches!(event, TerminalEvent::Resize { .. }))
            .collect()
    }
}

fn pressed(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerPressed { id, position }
}

fn moved(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerMoved { id, position }
}

fn lifted(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerLifted { id, position }
}

fn scrolled(events: &[TerminalEvent]) -> i32 {
    events
        .iter()
        .map(|event| match event {
            TerminalEvent::Scroll { lines, .. } => *lines,
            _ => 0,
        })
        .sum()
}

fn mouse_actions(events: &[TerminalEvent]) -> Vec<MouseAction> {
    events
        .iter()
        .filter_map(|event| match event {
            TerminalEvent::Mouse { action, .. } => Some(*action),
            _ => None,
        })
        .collect()
}

#[test]
fn a_finger_dragged_down_scrolls_back_like_the_wheel_without_clicking() {
    let screen = TerminalScreen::new(40, 10, WHITE);
    let mut host = Host::new(&screen, false);
    host.finger(pressed, Point::new(100.0, 20.0));
    for k in 1..=8 {
        host.finger(moved, Point::new(100.0, 20.0 + 20.0 * k as f32));
    }
    host.finger(lifted, Point::new(100.0, 180.0));
    let events = host.events();
    assert!(scrolled(&events) > 3, "{events:?}");
    assert!(mouse_actions(&events).is_empty(), "{events:?}");
}

#[test]
fn a_finger_dragged_up_scrolls_towards_newer_output() {
    let screen = TerminalScreen::new(40, 10, WHITE);
    let mut host = Host::new(&screen, false);
    host.finger(pressed, Point::new(100.0, 180.0));
    for k in 1..=8 {
        host.finger(moved, Point::new(100.0, 180.0 - 20.0 * k as f32));
    }
    host.finger(lifted, Point::new(100.0, 20.0));
    assert!(scrolled(&host.events()) < -3);
}

#[test]
fn a_quick_swipe_keeps_scrolling_after_the_finger_lifts() {
    let screen = TerminalScreen::new(40, 10, WHITE);
    let mut host = Host::new(&screen, false);
    host.finger(pressed, Point::new(100.0, 10.0));
    for k in 1..=8 {
        std::thread::sleep(Duration::from_millis(10));
        host.finger(moved, Point::new(100.0, 10.0 + 20.0 * k as f32));
    }
    host.finger(lifted, Point::new(100.0, 170.0));
    let during = scrolled(&host.events());
    let lifted = Instant::now();
    for frame in 1..=60 {
        host.redraw(lifted + Duration::from_millis(frame * 16));
    }
    let after = scrolled(&host.events());
    assert!(during > 0);
    assert!(after > 3, "the fling scrolled {after} more lines");
}

#[test]
fn a_sideways_drag_neither_scrolls_nor_clicks() {
    let screen = TerminalScreen::new(40, 10, WHITE);
    let mut host = Host::new(&screen, false);
    host.finger(pressed, Point::new(20.0, 100.0));
    for k in 1..=8 {
        host.finger(moved, Point::new(20.0 + 30.0 * k as f32, 102.0));
    }
    host.finger(lifted, Point::new(260.0, 102.0));
    assert!(
        host.events()
            .iter()
            .all(|event| matches!(event, TerminalEvent::Focus(_)))
    );
}

#[test]
fn a_tap_clicks_where_the_finger_landed() {
    let screen = TerminalScreen::new(40, 10, WHITE);
    let mut host = Host::new(&screen, false);
    host.finger(pressed, Point::new(100.0, 100.0));
    assert!(mouse_actions(&host.events()).is_empty());
    host.finger(lifted, Point::new(100.0, 100.0));
    assert_eq!(
        mouse_actions(&host.events()),
        vec![
            MouseAction::Press(mouse::Button::Left),
            MouseAction::Release(mouse::Button::Left)
        ]
    );
}

#[test]
fn a_long_press_drags_the_left_button_until_the_finger_lifts() {
    let screen = TerminalScreen::new(40, 10, WHITE);
    let mut host = Host::new(&screen, false);
    let start = Instant::now();
    host.finger(pressed, Point::new(100.0, 100.0));
    host.redraw(start + Duration::from_millis(450));
    host.finger(moved, Point::new(200.0, 150.0));
    host.finger(lifted, Point::new(200.0, 150.0));
    let events = host.events();
    assert_eq!(scrolled(&events), 0);
    assert_eq!(
        mouse_actions(&events),
        vec![
            MouseAction::Press(mouse::Button::Left),
            MouseAction::Drag(mouse::Button::Left),
            MouseAction::Release(mouse::Button::Left)
        ]
    );
}

#[test]
fn a_long_press_on_a_word_selects_it_natively() {
    let screen = TerminalScreen::new(40, 10, WHITE);
    screen.update(|w| {
        for (col, ch) in "hello world".chars().enumerate() {
            w.set_cell(col as u16, 0, Cell::new(ch, WHITE));
        }
    });
    let mut host = Host::new(&screen, true);
    let start = Instant::now();
    // The first cell of the first row.
    let at = Point::new(3.0, 3.0);
    host.finger(pressed, at);
    host.redraw(start + Duration::from_millis(450));
    host.finger(lifted, at);
    let events = host.events();
    assert!(
        events
            .iter()
            .any(|event| *event == TerminalEvent::Selected("hello".into())),
        "{events:?}"
    );
}
