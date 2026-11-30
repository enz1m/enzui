//! A pointer activation leaves a button without keyboard focus, so a later
//! Space reaches the window instead of activating the button again.

use enzui_widgets::button::enz_button;
use enzui_widgets::text_field::enz_text_field;
use iced::advanced::widget::Id;
use iced::advanced::widget::operation::focusable;
use iced::keyboard::{self, key::Named};
use iced::widget::column;
use iced::{Element, Point};
use iced_test::Simulator;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Split,
    Name(String),
}

fn view() -> Element<'static, Msg> {
    column![
        enz_text_field("Name", "", "", Msg::Name).id(Id::new("name")),
        enz_button("Split", Msg::Split).id(Id::new("split")),
    ]
    .into()
}

fn focused_count(ui: &mut Simulator<'_, Msg>) -> usize {
    ui.point_at(Point::new(5000.0, 5000.0));
    usize::from(ui.find(iced_test::selector::is_focused()).is_ok())
}

fn splits(ui: &mut Simulator<'_, Msg>) -> usize {
    ui.drain().filter(|m| *m == Msg::Split).count()
}

#[test]
fn a_clicked_button_does_not_answer_a_later_space() {
    let mut ui = Simulator::new(view());
    ui.operate(&mut focusable::focus(Id::new("name")));
    assert_eq!(focused_count(&mut ui), 1);

    ui.click(iced_test::selector::id(Id::new("split")))
        .expect("the button is visible");
    assert_eq!(splits(&mut ui), 1);
    assert_eq!(
        focused_count(&mut ui),
        0,
        "the click clears the field's focus and does not focus the button"
    );

    let status = ui.tap_key(keyboard::Key::Named(Named::Space));
    assert_eq!(
        splits(&mut ui),
        0,
        "Space after a click does not split again"
    );
    assert_eq!(status, iced::event::Status::Ignored);
}

#[test]
fn a_keyboard_activation_keeps_the_button_focused() {
    let mut ui = Simulator::new(view());
    ui.operate(&mut focusable::focus(Id::new("split")));

    let _ = ui.tap_key(keyboard::Key::Named(Named::Space));
    assert_eq!(splits(&mut ui), 1);
    let _ = ui.tap_key(keyboard::Key::Named(Named::Enter));
    assert_eq!(splits(&mut ui), 1);
    assert_eq!(focused_count(&mut ui), 1);
}
