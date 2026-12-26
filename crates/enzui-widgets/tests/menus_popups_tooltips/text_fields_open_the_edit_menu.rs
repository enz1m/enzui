//! Every field that takes text opens the same edit menu on a right click. Its
//! commands act on the field, and Cut waits for a selection.

use enzui_widgets::autocomplete_field::enz_autocomplete_field;
use enzui_widgets::chip_input::{ChipInputEvent, enz_chip_input};
use enzui_widgets::search_field::enz_search_field;
use iced::widget::text;
use iced::{Element, Event, Point, mouse};
use iced_test::Simulator;

#[test]
fn text_fields_open_the_edit_menu() {
    let results = |open: bool| {
        enz_search_field("abc", |value| value)
            .id("search")
            .width(300)
            .results(text("result"))
            .results_open(open)
            .into_element()
    };
    let fields: [(&str, Element<'_, String>); 4] = [
        ("search", results(false)),
        ("search with results", results(true)),
        (
            "autocomplete",
            enz_autocomplete_field::<(), _>("", "abc", Vec::new(), |value| value, |()| "".into())
                .into_element(),
        ),
        (
            "chips",
            enz_chip_input(&[], "abc", |event| match event {
                ChipInputEvent::Draft(value) => value,
                _ => "other".into(),
            })
            .into_element(),
        ),
    ];
    for (name, field) in fields {
        let mut ui = Simulator::with_size(iced::Settings::default(), (500., 500.), field);
        for command in ["Cut", "Select All", "Cut"] {
            ui.point_at(Point::new(60., 16.));
            let _ = ui.simulate([
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
            ]);
            assert!(
                ui.click(command).is_ok(),
                "{name}: no {command} in the menu"
            );
            let _ = ui.tap_key(iced::keyboard::key::Named::Escape);
        }
        let edits: Vec<_> = ui.into_messages().filter(String::is_empty).collect();
        assert_eq!(
            edits.len(),
            1,
            "{name}: only the second Cut has a selection"
        );
    }
}
