//! A titlebar search presents its results once a query is typed, not on a
//! bare focus: an empty field would otherwise open on a "no matches" notice
//! before anything was typed. `results_open(true)` still presents results
//! (recent searches) for an empty query.

use enzui_widgets::search_field::enz_titlebar_search;
use iced::{Element, Point};
use iced_test::Simulator;
use iced_test::simulator::click;

const MARKER: &str = "RESULT-MARKER";

fn search(query: &'static str, open: Option<bool>) -> Element<'static, String> {
    let mut field = enz_titlebar_search(query, |q| q)
        .placeholder("Search")
        .results(iced::widget::text(MARKER));
    if let Some(open) = open {
        field = field.results_open(open);
    }
    iced::widget::container(field.into_element())
        .padding(8)
        .width(600)
        .into()
}

/// Whether the results show after focusing the field with a click.
fn shown_after_focus(query: &'static str, open: Option<bool>) -> bool {
    let mut ui = Simulator::with_size(
        iced::Settings::default(),
        (800.0, 400.0),
        search(query, open),
    );
    ui.point_at(Point::new(200.0, 22.0));
    let _ = ui.simulate(click());
    ui.find(MARKER).is_ok()
}

#[test]
fn results_require_a_nonblank_query_unless_explicitly_opened() {
    for (query, open, expected) in [
        ("", None, false),
        ("   ", None, false),
        ("e", None, true),
        ("", Some(true), true),
    ] {
        assert_eq!(
            shown_after_focus(query, open),
            expected,
            "{query:?} {open:?}"
        );
    }
}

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
