use enzui_widgets::text_field::enz_text_field;
use iced::Point;
use iced::keyboard::key::Named;
use iced_test::{Simulator, simulator::click};

#[test]
fn submit_action_click_and_enter_share_validation() {
    for (value, valid, editable, read_only, expected) in [
        ("Dublin", true, true, false, 1),
        ("  ", true, true, false, 0),
        ("Dublin", false, true, false, 0),
        ("Dublin", true, false, false, 0),
        ("Dublin", true, true, true, 0),
    ] {
        for enter in [true, false] {
            let field = enz_text_field("", "City", value, |_| false)
                .submit_action("Add", true)
                .enabled(editable)
                .read_only(read_only)
                .submit_action_enabled(valid);
            let view: iced::Element<'_, bool> = iced::widget::container(field).width(300).into();
            let mut ui = Simulator::new(view);
            ui.point_at(Point::new(if enter { 30.0 } else { 270.0 }, 14.0));
            let _ = ui.simulate(click());
            if enter {
                let _ = ui.tap_key(Named::Enter);
            }
            assert_eq!(
                ui.into_messages().collect::<Vec<_>>(),
                vec![true; expected],
                "value={value:?}, enter={enter}"
            );
        }
    }
}
