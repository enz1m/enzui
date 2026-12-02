//! Touch drags scroll caller-owned offsets.

use enzui_widgets::offset_scrollbar::enz_offset_scrollbar;
use iced::widget::{button, space};
use iced::{Element, Length, Point};
use iced_test::Simulator;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Pressed,
    ScrollTo(f32),
}

fn finger(
    event: fn(iced::touch::Finger, Point) -> iced::touch::Event,
    id: u64,
    x: f32,
    y: f32,
) -> iced::Event {
    iced::Event::Touch(event(iced::touch::Finger(id), Point::new(x, y)))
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

/// A windowed list: one pressable row filling a 300 px viewport over 3000 px.
fn list(offset: f32) -> Element<'static, Msg> {
    enz_offset_scrollbar(
        button(space().width(Length::Fill).height(Length::Fill))
            .on_press(Msg::Pressed)
            .width(300)
            .height(300),
    )
    .content_len(3000.0)
    .viewport_len(300.0)
    .offset(offset)
    .on_scroll_to(Msg::ScrollTo)
    .into()
}

fn drag(ui: &mut Simulator<Msg>, from: (f32, f32), step: (f32, f32), steps: usize) {
    let mut events = vec![finger(pressed, 1, from.0, from.1)];
    let mut at = from;
    for _ in 0..steps {
        at = (at.0 + step.0, at.1 + step.1);
        events.push(finger(moved, 1, at.0, at.1));
    }
    events.push(finger(lifted, 1, at.0, at.1));
    let _ = ui.simulate(events);
}

#[test]
fn an_upward_touch_drag_scrolls_a_windowed_list_without_pressing_its_row() {
    let mut ui = Simulator::new(list(0.0));
    ui.point_at(Point::new(100.0, 250.0));
    drag(&mut ui, (100.0, 250.0), (0.0, -4.0), 40);
    let messages: Vec<Msg> = ui.into_messages().collect();
    assert!(!messages.contains(&Msg::Pressed), "{messages:?}");
    let last = messages
        .iter()
        .rev()
        .find_map(|m| match m {
            Msg::ScrollTo(px) => Some(*px),
            _ => None,
        })
        .expect("the list scrolls");
    // The scroll starts once the finger passes the slop and then follows it.
    assert!((140.0..=160.0).contains(&last), "{messages:?}");
}

#[test]
fn a_sideways_touch_leaves_a_windowed_list_alone() {
    let mut ui = Simulator::new(list(0.0));
    ui.point_at(Point::new(100.0, 150.0));
    drag(&mut ui, (100.0, 150.0), (4.0, 0.0), 10);
    let messages: Vec<Msg> = ui.into_messages().collect();
    assert!(
        !messages.iter().any(|m| matches!(m, Msg::ScrollTo(_))),
        "{messages:?}"
    );
}

#[test]
fn a_tap_still_presses_the_row() {
    let mut ui = Simulator::new(list(0.0));
    ui.point_at(Point::new(100.0, 150.0));
    let _ = ui.simulate([
        finger(pressed, 1, 100.0, 150.0),
        finger(lifted, 1, 100.0, 150.0),
    ]);
    let messages: Vec<Msg> = ui.into_messages().collect();
    assert_eq!(messages, [Msg::Pressed]);
}
