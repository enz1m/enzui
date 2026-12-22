//! A settings row keeps its label on one line and its control beside it for as
//! long as both fit.

use enzui_widgets::preferences_row::{EnzPreferencesRow, enz_preferences_row};
use iced::Rectangle;
use iced::widget::{container, text};
use iced_test::Simulator;

const TITLE: &str = "Lock after the screen turns off";

fn bounds(row: EnzPreferencesRow<'static, ()>, width: f32, labels: [&str; 2]) -> [Rectangle; 2] {
    let view = container(row).width(width);
    let mut ui: Simulator<'_, ()> =
        Simulator::with_size(iced::Settings::default(), (800.0, 400.0), view);
    labels.map(|label| ui.find(label).expect("the row shows it").bounds())
}

fn share_a_line([label, value]: [Rectangle; 2]) -> bool {
    (label.center_y() - value.center_y()).abs() < 1.0
}

#[test]
fn a_label_wraps_or_stacks_only_when_its_row_is_full() {
    let menu = |width| {
        let row = enz_preferences_row(TITLE)
            .icon("lock")
            .accessory_width(200.0)
            .value_menu("Off", false, (), (), vec![("Off".to_owned(), ())]);
        bounds(row, width, [TITLE, "Off"])
    };
    let (narrow, wide) = (menu(360.0), menu(700.0));
    assert_eq!(narrow[0].height, wide[0].height, "the label wrapped");
    assert!(share_a_line(narrow));

    let slider = |width| {
        let row = enz_preferences_row("Volume").control(container(text("64%")).width(320));
        bounds(row, width, ["Volume", "64%"])
    };
    assert!(share_a_line(slider(520.0)));
    assert!(!share_a_line(slider(400.0)));
}

#[test]
fn a_choice_is_made_anywhere_in_its_row_but_on_its_buttons() {
    use enzui_widgets::toolbar_icon::enz_toolbar_icon;
    let row = enz_preferences_row("Python")
        .radio(false, "chosen")
        .suffix(enz_toolbar_icon("pencil", "edited").aria_label("Edit"));
    let mut ui = Simulator::with_size(
        iced::Settings::default(),
        (400.0, 100.0),
        container(row).width(400.0),
    );
    ui.click("Python").expect("the row shows its title");
    ui.point_at(iced::Point::new(200.0, 20.0));
    let _ = ui.simulate(iced_test::simulator::click());
    ui.point_at(iced::Point::new(375.0, 20.0));
    let _ = ui.simulate(iced_test::simulator::click());
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(messages, ["chosen", "chosen", "edited"]);
}
