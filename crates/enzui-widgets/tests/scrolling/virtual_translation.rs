//! Scrolling within mounted rows only changes the translation.
use enzui_core::virtual_grid::{TileGrid, TileProvider};
use enzui_core::virtual_sequence::{ItemProvider, KeyedProvider, SequenceKey};
use enzui_widgets::scroll_view::{ScrollTranslation, enz_scroll_view};
use enzui_widgets::virtual_grid::enz_virtual_grid;
use enzui_widgets::virtual_list::enz_virtual_list;
use iced::advanced::graphics::core::shell::{Invalidation, Waker};
use iced::advanced::layout::Measure as _;
use iced::advanced::widget::Tree;
use iced::advanced::{Layout, Shell, layout, mouse};
use iced::{Element, Event, Length, Point, Rectangle, Size, window};

struct Rows;
impl ItemProvider<u64> for Rows {
    fn len(&self) -> u64 {
        100_000
    }
    fn item(&self, index: u64) -> Option<u64> {
        (index < self.len()).then_some(index)
    }
}
impl KeyedProvider<u64> for Rows {
    fn key(&self, index: u64) -> Option<SequenceKey> {
        (index < self.len()).then(|| SequenceKey::new(index.to_string()))
    }
}
impl TileProvider<u64> for Rows {}

fn list(cell: &ScrollTranslation, overscan: usize) -> Element<'static, ()> {
    enz_virtual_list(&Rows, 40.0, |_, i| {
        iced::widget::text(format!("Row {i}")).into()
    })
    .overscan(overscan)
    .viewport_height(400.0)
    .self_scrolling(cell.clone())
    .into_element()
}
fn renderer() -> iced::Renderer {
    iced::futures::executor::block_on(<iced::Renderer as iced::advanced::renderer::Headless>::new(
        iced::advanced::renderer::Settings::default(),
        Some("tiny-skia"),
    ))
    .unwrap()
}
fn measure(view: &mut Element<'_, ()>, tree: &mut Tree, renderer: &iced::Renderer) -> layout::Node {
    tree.diff(view.as_widget_mut());
    view.as_widget_mut().measure_snapshot(
        tree,
        renderer,
        &layout::Limits::new(Size::ZERO, Size::new(480.0, 400.0)),
    )
}
fn step(
    view: &mut Element<'_, ()>,
    tree: &mut Tree,
    node: &layout::Node,
    renderer: &iced::Renderer,
    delta: f32,
) -> Invalidation {
    let mut bus = iced::advanced::shell::Bus::new();
    let mut shell = Shell::new(&window::Headless, Waker::noop(), &mut bus);
    let at = mouse::Cursor::Available(Point::new(20.0, 20.0));
    let viewport = Rectangle::with_size(Size::new(480.0, 400.0));
    if delta != 0.0 {
        view.as_widget_mut().update(
            tree,
            &Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -delta },
            }),
            Layout::of(node),
            at,
            renderer,
            &mut shell,
            &viewport,
        );
    }
    view.as_widget_mut().update_frame(
        tree,
        &Event::Window(window::Event::RedrawRequested(iced::time::Instant::now())),
        Layout::of(node),
        at,
        renderer,
        &mut shell,
        &viewport,
    );
    shell.invalidation()
}
#[test]
fn scrolling_reuses_mounted_content_until_a_spacer_would_show() {
    let renderer = renderer();
    let cell = ScrollTranslation::new();
    for (mut view, virtualized) in [
        (list(&cell, 2), true),
        (
            enz_virtual_grid(&Rows, TileGrid::new(80.0, 40.0), |_, _| {
                iced::widget::Space::new().into()
            })
            .overscan_px(80.0)
            .self_scrolling(cell.clone())
            .into_element(),
            true,
        ),
        (
            enz_scroll_view(
                iced::widget::Space::new()
                    .width(Length::Fill)
                    .height(4000.0),
            )
            .publish_translation(cell.clone())
            .into_element(),
            false,
        ),
    ] {
        cell.set(iced::Vector::ZERO);
        let mut tree = Tree::new(&view);
        let node = measure(&mut view, &mut tree, &renderer);
        let _ = step(&mut view, &mut tree, &node, &renderer, 0.0);
        for y in 1..=4 {
            assert_eq!(
                step(&mut view, &mut tree, &node, &renderer, 8.0),
                Invalidation::None
            );
            assert_eq!(cell.get().y, y as f32 * 8.0);
        }
        let jump = step(&mut view, &mut tree, &node, &renderer, 400.0);
        assert_eq!(
            jump,
            if virtualized {
                Invalidation::Widgets
            } else {
                Invalidation::None
            }
        );
        assert_eq!(cell.get().y, 432.0);
    }
}
#[test]
fn zero_overscan_rebuilds_as_soon_as_the_next_row_enters() {
    let renderer = renderer();
    let cell = ScrollTranslation::new();
    let mut view = list(&cell, 0);
    let mut tree = Tree::new(&view);
    let node = measure(&mut view, &mut tree, &renderer);
    let _ = step(&mut view, &mut tree, &node, &renderer, 0.0);
    assert_eq!(
        step(&mut view, &mut tree, &node, &renderer, 1.0),
        Invalidation::Widgets
    );
}

#[test]
fn reverse_scroll_rebuilds_at_the_leading_spacer() {
    let renderer = renderer();
    let cell = ScrollTranslation::new();
    let mut view = list(&cell, 2);
    let mut tree = Tree::new(&view);
    let node = measure(&mut view, &mut tree, &renderer);
    let _ = step(&mut view, &mut tree, &node, &renderer, 0.0);
    assert_eq!(
        step(&mut view, &mut tree, &node, &renderer, 400.0),
        Invalidation::Widgets
    );
    view = list(&cell, 2);
    let node = measure(&mut view, &mut tree, &renderer);
    assert_eq!(
        step(&mut view, &mut tree, &node, &renderer, -80.0),
        Invalidation::None
    );
    assert_eq!(cell.get().y, 320.0);
    assert_eq!(
        step(&mut view, &mut tree, &node, &renderer, -1.0),
        Invalidation::Widgets
    );
}
