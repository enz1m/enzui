//! A quiet line under a phone's title bar while the page has scrolled beneath it.
//!
//! Wraps a page's content: the title bar rests on the page's own background, and once the
//! content under it is scrolled more than [`SCROLLED`] a one-pixel divider marks where it goes
//! under the bar; back at the top the line is gone. Any vertical scroll container that starts at
//! the line counts (one further down the page, under a row of chips say, doesn't pass under the
//! bar), so apps need no scroll messages for it.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Id, Operation, Tree, operation, tree};
use iced::advanced::{Shell, Widget, mouse, overlay, renderer};
use iced::{Background, Color, Element, Event, Length, Rectangle, Size, Vector, window};

/// How far a page scrolls before the line shows
pub const SCROLLED: f32 = 4.0;
/// A scroll container starting this far below the line still passes under the bar (a page's own
/// top padding)
const REACH: f32 = 24.0;

/// Draw the line `offset` below the content's top (a floating bar's height; 0 for content under
/// the bar) while the content is scrolled. `enabled` off only passes the content through.
pub fn enz_scroll_edge<'a, Message>(
    content: impl Into<Element<'a, Message>>,
    offset: f32,
    enabled: bool,
) -> ScrollEdge<'a, Message> {
    ScrollEdge { content: content.into(), offset, enabled }
}

/// See the [module docs](self)
pub struct ScrollEdge<'a, Message> {
    content: Element<'a, Message>,
    offset: f32,
    enabled: bool,
}

#[derive(Debug, Default)]
struct State {
    scrolled: bool,
}

/// Finds the first vertical scroll container at the line; what is inside it isn't visited
struct Probe {
    line: f32,
    width: f32,
    found: Option<f32>,
}

impl Operation for Probe {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if self.found.is_none() {
            operate(self);
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content: Size,
        translation: Vector,
        _state: &mut dyn operation::Scrollable,
    ) {
        if self.found.is_none()
            && content.height > bounds.height
            && bounds.width > self.width / 2.0
            && bounds.y <= self.line + REACH
            && bounds.y + bounds.height > self.line
        {
            self.found = Some(translation.y);
        }
    }
}

impl<Message> ScrollEdge<'_, Message> {
    /// Look at the scroll position again; true if the line came or went
    fn refresh(&mut self, tree: &mut Tree, layout: Layout, renderer: &iced::Renderer) -> bool {
        let bounds = layout.bounds();
        let scrolled = self.enabled && {
            let mut probe = Probe { line: bounds.y + self.offset, width: bounds.width, found: None };
            self.content.as_widget_mut().operate(&mut tree.children[0], layout, &bounds, renderer, &mut probe);
            probe.found.is_some_and(|y| y > SCROLLED)
        };
        let state = tree.state.downcast_mut::<State>();
        std::mem::replace(&mut state.scrolled, scrolled) != scrolled
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for ScrollEdge<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &layout::Limits) {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        layout::pass_through(tree, 0);
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout, viewport: &Rectangle, renderer: &iced::Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, viewport, renderer, operation);
    }

    fn frame_interest(&self, tree: &Tree) -> bool {
        crate::frame_routing::interest_opaque(tree)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, shell, viewport);
        crate::frame_routing::refresh_opaque_child(&self.content, tree, 0);
        // a scroll of any kind (finger, fling, wheel, a jump) ends in a frame
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) && self.refresh(tree, layout, renderer) {
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        if tree.state.downcast_ref::<State>().scrolled {
            let bounds = layout.bounds();
            let line = Rectangle { y: bounds.y + self.offset, height: 1.0, ..bounds };
            let color = line_color(theme);
            // (its own layer: over the content's)
            iced::advanced::Renderer::with_layer(renderer, line, |renderer| {
                iced::advanced::Renderer::fill_quad(
                    renderer,
                    renderer::Quad { bounds: line, ..Default::default() },
                    Background::Color(color),
                );
            });
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &iced::Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation, window)
    }
}

/// The line's colour: the theme's border, softened towards the page
#[must_use]
pub fn line_color(theme: &iced::Theme) -> Color {
    let p = crate::theme_lookup::palette(theme);
    Color { a: p.border.a * 0.5, ..p.border }
}

impl<'a, Message: 'a> From<ScrollEdge<'a, Message>> for Element<'a, Message> {
    fn from(edge: ScrollEdge<'a, Message>) -> Self {
        Element::new(edge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct At;
    impl operation::Scrollable for At {
        fn snap_to(
            &mut self,
            _: operation::scrollable::RelativeOffset<Option<f32>>,
            _: iced::widget::operation::Animation,
            _: Rectangle,
            _: Size,
        ) {
        }
        fn scroll_to(
            &mut self,
            _: operation::scrollable::AbsoluteOffset<Option<f32>>,
            _: iced::widget::operation::Animation,
            _: Rectangle,
            _: Size,
        ) {
        }
        fn scroll_by(
            &mut self,
            _: operation::scrollable::AbsoluteOffset,
            _: iced::widget::operation::Animation,
            _: Rectangle,
            _: Size,
        ) {
        }
    }

    fn probe(y: f32, content: f32, scroll: f32) -> Option<f32> {
        let mut p = Probe { line: 56.0, width: 360.0, found: None };
        let bounds = Rectangle { x: 0.0, y, width: 360.0, height: 600.0 };
        p.scrollable(None, bounds, Size::new(360.0, content), Vector::new(0.0, scroll), &mut At);
        p.found
    }

    #[test]
    fn only_a_scroller_at_the_bar_counts() {
        assert_eq!(probe(56.0, 900.0, 30.0), Some(30.0));
        // under a floating bar, from the screen's top
        assert_eq!(probe(0.0, 900.0, 30.0), Some(30.0));
        // below a row of chips
        assert_eq!(probe(110.0, 900.0, 30.0), None);
        // fits: nothing to scroll
        assert_eq!(probe(56.0, 400.0, 0.0), None);
    }
}
