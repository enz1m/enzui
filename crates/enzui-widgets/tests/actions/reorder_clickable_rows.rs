//! Dragging a clickable row takes the pointer from every row: hover ends when
//! the drag starts, and the release reorders without activating a row or
//! leaving it pressed.

use enzui_widgets::reorder_list::enz_reorder_list;
use iced::widget::{button, mouse_area, space};
use iced::{Element, Event, Length, Point, mouse};
use iced_test::Simulator;

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Enter(usize),
    Exit(usize),
    Open(usize),
    Drop,
}

fn row(index: usize) -> (String, Element<'static, Msg>) {
    let row = mouse_area(
        button(space().width(Length::Fill).height(30.0))
            .padding(0)
            .on_press(Msg::Open(index)),
    )
    .on_enter(Msg::Enter(index))
    .on_exit(Msg::Exit(index));
    (index.to_string(), row.into())
}

fn move_to(ui: &mut Simulator<'_, Msg>, y: f32) {
    let position = Point::new(20.0, y);
    ui.point_at(position);
    let _ = ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position })]);
}

#[test]
fn a_drag_ends_hover_and_press_on_the_rows() {
    let list = enz_reorder_list((0..3).map(row), |_| Msg::Drop)
        .drag_through_children(true)
        .into_element();
    let mut ui = Simulator::new(list);
    let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
    let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));

    move_to(&mut ui, 10.0);
    let _ = ui.simulate([press]);
    for y in [25.0, 26.0, 50.0, 80.0] {
        move_to(&mut ui, y);
    }
    let _ = ui.simulate([release.clone()]);
    move_to(&mut ui, 10.0);
    let _ = ui.simulate([release]);

    let messages: Vec<Msg> = ui.into_messages().collect();
    assert_eq!(
        messages,
        [Msg::Enter(0), Msg::Exit(0), Msg::Drop, Msg::Enter(0)]
    );
}
