//! A window with a transparent margin around its panel keeps tooltips out of it.

use enzui_widgets::tooltip::FadeTooltip;
use iced::widget::{container, space, tooltip::Position};
use iced::{Element, Event, Length, Padding, Point, mouse, window};
use iced_test::Simulator;

/// The right edge of the tip over a control in the right corner of a 300 px window.
fn tip_edge(insets: Padding) -> f32 {
    let control = space().width(20).height(20);
    let view: Element<'_, ()> = container(
        FadeTooltip::new(
            control.into(),
            "A tip wider than its control",
            Position::Bottom,
        )
        .insets(insets),
    )
    .align_right(Length::Fill)
    .padding(Padding::ZERO.right(40))
    .into();
    let mut ui = Simulator::with_size(iced::Settings::default(), (300.0, 100.0), view);
    let position = Point::new(250.0, 10.0);
    ui.point_at(position);
    let _ = ui.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position }),
        Event::Window(window::Event::RedrawRequested(iced::time::Instant::now())),
    ]);
    let tip = ui
        .find("A tip wider than its control")
        .expect("the tip is shown");
    let bounds = tip.bounds();
    bounds.x + bounds.width
}

#[test]
fn insets_keep_a_tooltip_out_of_the_window_margin() {
    assert!(tip_edge(Padding::ZERO) > 272.0);
    assert!(tip_edge(Padding::ZERO.right(28)) <= 272.0);
}
