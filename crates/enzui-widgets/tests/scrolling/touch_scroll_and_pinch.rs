//! Touch drags scroll caller-owned offsets, and two fingers pinch-zoom.

use enzui_core::zoom_levels::ZoomStep;
use enzui_widgets::offset_scrollbar::enz_offset_scrollbar;
use enzui_widgets::zoom_wheel::enz_zoom_wheel;
use iced::widget::{button, container, space};
use iced::{Element, Length, Point};
use iced_test::Simulator;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Pressed,
    ScrollTo(f32),
    ParentScroll(f32),
    Zoom(ZoomStep),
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

fn zoomable() -> Element<'static, Msg> {
    enz_zoom_wheel(container(space()).width(400).height(400), Msg::Zoom).into_element()
}

#[test]
fn two_fingers_spreading_zoom_in_and_closing_zoom_out() {
    let mut spread = Simulator::new(zoomable());
    let mut events = vec![
        finger(pressed, 1, 180.0, 200.0),
        finger(pressed, 2, 220.0, 200.0),
    ];
    for k in 1..=20 {
        let r = 20.0 + 6.0 * k as f32;
        events.push(finger(moved, 1, 200.0 - r, 200.0));
        events.push(finger(moved, 2, 200.0 + r, 200.0));
    }
    let _ = spread.simulate(events);
    let messages: Vec<Msg> = spread.into_messages().collect();
    assert!(messages.contains(&Msg::Zoom(ZoomStep::In)), "{messages:?}");
    assert!(
        !messages.contains(&Msg::Zoom(ZoomStep::Out)),
        "{messages:?}"
    );

    let mut close = Simulator::new(zoomable());
    let mut events = vec![
        finger(pressed, 1, 60.0, 200.0),
        finger(pressed, 2, 340.0, 200.0),
    ];
    for k in 1..=20 {
        let r = 140.0 - 6.0 * k as f32;
        events.push(finger(moved, 1, 200.0 - r, 200.0));
        events.push(finger(moved, 2, 200.0 + r, 200.0));
    }
    let _ = close.simulate(events);
    let messages: Vec<Msg> = close.into_messages().collect();
    assert!(messages.contains(&Msg::Zoom(ZoomStep::Out)), "{messages:?}");
}

#[test]
fn a_second_pinch_after_lifting_zooms_again() {
    let mut ui = Simulator::new(zoomable());
    let gesture = |from: f32, to: f32| {
        let mut events = vec![
            finger(pressed, 1, 200.0 - from, 200.0),
            finger(pressed, 2, 200.0 + from, 200.0),
        ];
        let mut r = from;
        for k in 1..=20 {
            r = from + (to - from) * k as f32 / 20.0;
            events.push(finger(moved, 1, 200.0 - r, 200.0));
            events.push(finger(moved, 2, 200.0 + r, 200.0));
        }
        events.push(finger(lifted, 1, 200.0 - r, 200.0));
        events.push(finger(lifted, 2, 200.0 + r, 200.0));
        events
    };
    let _ = ui.simulate(gesture(20.0, 140.0));
    let _ = ui.simulate(gesture(140.0, 20.0));
    let messages: Vec<Msg> = ui.into_messages().collect();
    assert!(messages.contains(&Msg::Zoom(ZoomStep::In)), "{messages:?}");
    assert!(messages.contains(&Msg::Zoom(ZoomStep::Out)), "{messages:?}");
}

#[test]
fn an_unrelated_touch_cancellation_leaves_the_pinch_active() {
    let mut ui = Simulator::new(zoomable());
    let _ = ui.simulate([
        finger(pressed, 1, 180.0, 200.0),
        finger(pressed, 2, 220.0, 200.0),
        finger(pressed, 3, 300.0, 200.0),
        finger(
            |id, position| iced::touch::Event::FingerLost { id, position },
            3,
            300.0,
            200.0,
        ),
        finger(moved, 2, 250.0, 200.0),
    ]);
    assert!(
        ui.into_messages()
            .any(|message| message == Msg::Zoom(ZoomStep::In))
    );
}

#[test]
fn a_pinch_starts_where_the_first_finger_is_when_the_second_lands() {
    let mut ui = Simulator::new(zoomable());
    let _ = ui.simulate([
        finger(pressed, 1, 180.0, 200.0),
        finger(moved, 1, 120.0, 200.0),
        finger(pressed, 2, 220.0, 200.0),
        finger(moved, 1, 119.0, 200.0),
    ]);
    assert!(ui.into_messages().next().is_none());
}

#[test]
fn a_windowed_list_keeps_touch_moves_from_its_parent() {
    let mut ui = Simulator::new(
        iced::widget::scrollable(iced::widget::column![list(0.0), space().height(1000)])
            .height(200)
            .on_scroll(|scroll| Msg::ParentScroll(scroll.viewport.absolute_offset().y)),
    );
    ui.point_at(Point::new(100.0, 150.0));
    let _ = ui.simulate([finger(pressed, 1, 100.0, 150.0)]);
    for step in 1..=6 {
        let y = 150.0 - 12.0 * step as f32;
        ui.point_at(Point::new(100.0, y));
        let _ = ui.simulate([finger(moved, 1, 100.0, y)]);
    }
    let messages: Vec<_> = ui.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Msg::ScrollTo(px) if *px > 40.0)),
        "{messages:?}"
    );
    assert!(
        !messages
            .iter()
            .any(|m| matches!(m, Msg::ParentScroll(px) if *px > 0.0)),
        "{messages:?}"
    );
}

#[derive(Debug, Clone)]
enum EditorMsg {
    Edit(iced::widget::text_editor::Action),
    ScrollTo(f32),
}

#[test]
fn a_child_that_scrolls_itself_keeps_the_touch_from_the_bar() {
    let text: String = (0..200).map(|i| format!("line {i}\n")).collect();
    let content = iced::widget::text_editor::Content::with_text(&text);
    let editor = iced::widget::text_editor(&content)
        .height(Length::Fill)
        .on_action(EditorMsg::Edit);
    let element: Element<'_, EditorMsg> = enz_offset_scrollbar(editor)
        .content_len(3000.0)
        .viewport_len(300.0)
        .offset(0.0)
        .on_scroll_to(EditorMsg::ScrollTo)
        .into();
    let mut ui = Simulator::new(element);
    ui.point_at(Point::new(100.0, 250.0));
    let _ = ui.simulate([iced::Event::Window(iced::window::Event::RedrawRequested(
        iced::time::Instant::now(),
    ))]);
    let mut events = vec![finger(pressed, 1, 100.0, 250.0)];
    for k in 1..=30 {
        events.push(finger(moved, 1, 100.0, 250.0 - 5.0 * k as f32));
    }
    events.push(finger(lifted, 1, 100.0, 100.0));
    let _ = ui.simulate(events);
    let messages: Vec<EditorMsg> = ui.into_messages().collect();
    assert!(
        !messages.iter().any(|m| matches!(m, EditorMsg::ScrollTo(_))),
        "{messages:?}"
    );
    assert!(
        messages.iter().any(|m| matches!(
            m,
            EditorMsg::Edit(iced::widget::text_editor::Action::Scroll { .. })
        )),
        "{messages:?}"
    );
}
