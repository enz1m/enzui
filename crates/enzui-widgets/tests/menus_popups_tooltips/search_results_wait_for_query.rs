//! A titlebar search presents its results once a query is typed, not on a
//! bare focus: an empty field would otherwise open on a "no matches" notice
//! before anything was typed. `results_open(true)` still presents results
//! (recent searches) for an empty query.

use enzui_widgets::search_field::enz_titlebar_search;
use iced::Point;
use iced_test::Simulator;
use iced_test::simulator::click;

#[test]
fn clear_returns_focus_to_the_input() {
    use iced::keyboard::key::Named;
    use iced_test::simulator::press_key;

    for pointer in [true, false] {
        let field = enz_titlebar_search("abc", |q| q).width(300).into_element();
        let mut ui = Simulator::with_size(iced::Settings::default(), (500., 200.), field);
        ui.point_at(Point::new(if pointer { 278. } else { 80. }, 16.));
        let _ = ui.simulate(click());
        if !pointer {
            let _ = ui.simulate([press_key(Named::Escape, None)]);
        }
        assert_eq!(ui.drain().collect::<Vec<_>>(), [""]);
        let _ = ui.typewrite("x");
        assert_eq!(ui.into_messages().count(), 1);
    }
}
