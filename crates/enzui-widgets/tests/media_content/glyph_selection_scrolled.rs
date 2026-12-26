//! A drag on scrolled content selects between the carets under the pointer.

use enzui_core::glyph_selection::{Glyph, GlyphText};
use enzui_widgets::glyph_selection::enz_glyph_selection;
use iced::widget::{Space, column, scrollable};
use iced::{Event, Point, mouse, window};
use iced_test::Simulator;
use std::ops::Range;

#[test]
fn a_drag_on_scrolled_text_follows_the_pointer() {
    let text = GlyphText::new(
        (0..40)
            .map(|i| {
                let (row, col) = (i / 10, i % 10);
                Glyph::new('a', [col as f32 * 10.0, row as f32 * 20.0, 10.0, 20.0], row)
            })
            .collect(),
    );
    let page = enz_glyph_selection(Space::new().width(100).height(80), &text)
        .on_finish(|range: Range<usize>| range);
    let mut ui = Simulator::with_size(
        iced::Settings::default(),
        (200.0, 80.0),
        scrollable(column![Space::new().width(100).height(500), page].width(200))
            .height(80)
            .anchor_bottom(),
    );
    let _ = ui.simulate([Event::Window(window::Event::RedrawRequested(
        iced::time::Instant::now(),
    ))]);
    ui.point_at(Point::new(21.0, 30.0));
    let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);
    let end = Point::new(51.0, 50.0);
    ui.point_at(end);
    let _ = ui.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: end }),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    assert_eq!(ui.into_messages().collect::<Vec<_>>(), vec![12..25]);
}
