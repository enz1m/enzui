//! A stepper's value can be typed in place: click it, type, then Enter or
//! click away; Escape cancels. Typed values clamp to the range, and an
//! uneditable stepper ignores typing.

use enzui_widgets::stepper::enz_stepper;
use iced::keyboard::key::Named;
use iced::{Element, Point};
use iced_test::Simulator;
use iced_test::simulator::click;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Changed(i32),
}

fn whole(editable: bool) -> Element<'static, Msg> {
    iced::widget::column![
        enz_stepper(7, Msg::Changed)
            .max(100)
            .editable(editable)
            .aria_label("Copies"),
        iced::widget::Space::new().height(40),
    ]
    .into()
}

/// Clicks the value cell, types `text`, then taps `end` (if any), and
/// returns what the stepper published.
fn type_into(view: Element<'static, Msg>, text: &str, end: Option<Named>) -> Vec<Msg> {
    let mut ui = Simulator::new(view);
    ui.point_at(Point::new(50.0, 16.0));
    let _ = ui.simulate(click());
    let _ = ui.typewrite(text);
    if let Some(end) = end {
        let _ = ui.tap_key(end);
    }
    ui.into_messages().collect()
}

#[test]
fn only_enter_on_an_editable_stepper_commits_typing() {
    for (editable, key, expected) in [
        (true, Named::Enter, Some(42)),
        (true, Named::Escape, None),
        (false, Named::Enter, None),
    ] {
        assert_eq!(
            type_into(whole(editable), "42", Some(key)),
            expected.map(Msg::Changed).as_slice(),
            "editable={editable}, key={key:?}"
        );
    }
}

/// Minutes shown as a clock time: the readout is not the number.
fn clock(editable: Option<bool>) -> Element<'static, Msg> {
    let stepper = enz_stepper(540, Msg::Changed)
        .max(23 * 60)
        .step(60)
        .value_text("9:00 AM")
        .aria_label("Start");
    let stepper = match editable {
        Some(e) => stepper.editable(e),
        None => stepper,
    };
    iced::widget::column![stepper, iced::widget::Space::new().height(40)].into()
}

#[test]
fn a_value_text_readout_requires_explicit_editing() {
    for (editable, expected) in [(None, None), (Some(true), Some(600))] {
        assert_eq!(
            type_into(clock(editable), "600", Some(Named::Enter)),
            expected.map(Msg::Changed).as_slice(),
            "editable={editable:?}"
        );
    }
}

/// `h:mm` read back as minutes, the inverse of the readout.
fn parse_clock(text: &str) -> Option<i32> {
    let (h, m) = text.trim().split_once(':')?;
    Some(h.trim().parse::<i32>().ok()? * 60 + m.trim().parse::<i32>().ok()?)
}

fn parsed_clock() -> Element<'static, Msg> {
    iced::widget::column![
        enz_stepper(540, Msg::Changed)
            .max(23 * 60)
            .step(60)
            .value_text("9:00")
            .parse_value_text(parse_clock)
            .aria_label("Start"),
        iced::widget::Space::new().height(40),
    ]
    .into()
}

#[test]
fn parsed_readouts_commit_clamped_minutes_only_for_valid_input() {
    for (input, expected) in [
        ("10:30", Some(630)),
        ("23:45", Some(23 * 60)),
        ("soon", None),
    ] {
        assert_eq!(
            type_into(parsed_clock(), input, Some(Named::Enter)),
            expected.map(Msg::Changed).as_slice(),
            "{input}"
        );
    }
}

#[test]
fn backspace_edits_the_shown_text() {
    let mut ui = Simulator::new(parsed_clock());
    ui.point_at(Point::new(50.0, 16.0));
    let _ = ui.simulate(click());
    let _ = ui.tap_key(Named::Backspace);
    let _ = ui.typewrite("8:15");
    let _ = ui.tap_key(Named::Enter);
    assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Msg::Changed(495)]);
}

fn bounded(value: i32) -> Element<'static, Msg> {
    enz_stepper(value, Msg::Changed)
        .min(1)
        .max(12)
        .step(3)
        .into()
}

fn redraw_at(start: iced::time::Instant, millis: u64) -> iced::Event {
    iced::Event::Window(iced::window::Event::RedrawRequested(
        start + std::time::Duration::from_millis(millis),
    ))
}

#[test]
fn held_plus_accelerates_through_rebuilds_and_stops_at_the_bound() {
    use iced::{Event, mouse};

    let mut ui = Simulator::new(bounded(1));
    ui.point_at(Point::new(87.0, 16.0));
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    let start = iced::time::Instant::now();
    for (millis, expected) in [
        (350, None),
        (430, Some(4)),
        (570, None),
        (610, Some(7)),
        (752, Some(10)),
        (867, Some(12)),
        (1100, None),
    ] {
        let _ = ui.simulate([redraw_at(start, millis)]);
        assert_eq!(
            ui.drain().collect::<Vec<_>>(),
            expected.map(Msg::Changed).into_iter().collect::<Vec<_>>(),
            "redraw at {millis} ms"
        );
        if let Some(value) = expected {
            ui = ui.rebuild(bounded(value));
        }
    }
    ui = ui.rebuild(bounded(10));
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonReleased(
        mouse::Button::Left,
    ))]);
    assert!(ui.drain().next().is_none());
}

#[test]
fn only_the_held_input_can_repeat_and_leaving_cancels_the_press() {
    use iced::{Event, mouse, touch};

    let minus = Point::new(12.0, 16.0);
    let outside = Point::new(50.0, 16.0);
    let owner = touch::Finger(1);
    let mut ui = Simulator::new(bounded(12));
    ui.point_at(minus);
    let _ = ui.simulate([Event::Touch(touch::Event::FingerPressed {
        id: owner,
        position: minus,
    })]);
    let start = iced::time::Instant::now();
    let _ = ui.simulate([Event::Touch(touch::Event::FingerLost {
        id: touch::Finger(2),
        position: minus,
    })]);
    let _ = ui.simulate([redraw_at(start, 430)]);
    assert_eq!(ui.drain().collect::<Vec<_>>(), [Msg::Changed(9)]);
    ui = ui.rebuild(bounded(9));
    let _ = ui.simulate([
        Event::Touch(touch::Event::FingerMoved {
            id: owner,
            position: outside,
        }),
        Event::Touch(touch::Event::FingerMoved {
            id: owner,
            position: minus,
        }),
        redraw_at(start, 650),
        Event::Touch(touch::Event::FingerLifted {
            id: owner,
            position: minus,
        }),
    ]);
    ui.point_at(minus);
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    ui.point_at(outside);
    let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved {
        position: outside,
    })]);
    ui.point_at(minus);
    let _ = ui.simulate([
        redraw_at(start, 1000),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    assert!(ui.drain().next().is_none());
}
