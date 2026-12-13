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
