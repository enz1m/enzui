//! Tab content that keeps one height, whichever page is showing.
//!
//! Every page is laid out at the offered width and the area takes the height
//! of the tallest one, up to the offered height. Only the selected page is
//! drawn, receives input and is announced. Each page keeps its own state, so
//! a scroll position or an unfinished edit survives a change of tab.
//!
//! Give it natural-height pages and put the scrolling around it, or give each
//! page a shrinking scroll view of its own when pages scroll separately. All
//! pages are built on every view, so use it for a few light pages, such as a
//! properties dialog. [`crate::properties_dialog`] uses it under its tabs.

use iced::advanced::layout::{self, Limits, Measure as _};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Layout, Shell, Widget, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Size, Vector};

/// The pages and the one showing. See the module docs.
#[must_use]
pub struct EnzSteadyPages<'a, Message> {
    pages: Vec<Element<'a, Message>>,
    selected: usize,
}

/// Show `pages[selected]` in an area as tall as the tallest page.
///
/// An out-of-range selection shows the first page; an empty list shows nothing.
pub fn enz_steady_pages<'a, Message>(
    pages: Vec<Element<'a, Message>>,
    selected: usize,
) -> EnzSteadyPages<'a, Message> {
    let selected = if selected < pages.len() { selected } else { 0 };
    EnzSteadyPages { pages, selected }
}

impl<'a, Message: 'a> EnzSteadyPages<'a, Message> {
    /// Consume this layout into an [`Element`].
    #[must_use]
    pub fn into_element(self) -> Element<'a, Message> {
        Element::new(self)
    }
}

impl<Message> EnzSteadyPages<'_, Message> {
    fn child<'l>(&self, layout: Layout, tree: &'l Tree) -> Option<(Layout, &'l Tree)> {
        layout.iter(&tree.children).nth(self.selected)
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for EnzSteadyPages<'_, Message> {
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.pages);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &Limits) {
        let available = limits.max();
        let page_limits = Limits::with_compression(
            Size::ZERO,
            available,
            Size::new(limits.compression().width, true),
        );
        let nodes: Vec<layout::Node> = self
            .pages
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(page, state)| page.as_widget_mut().measure(state, renderer, &page_limits))
            .collect();
        let tallest = nodes
            .iter()
            .fold(Size::ZERO, |size: Size, node| size.max(node.size()));
        let width = if limits.compression().width || !available.width.is_finite() {
            tallest.width
        } else {
            available.width
        };
        layout::Node::with_children(
            Size::new(width, tallest.height.max(limits.min().height)),
            nodes,
        )
        .apply(tree);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        let selected = self.selected;
        operation.container(None, layout.bounds(), viewport);
        operation.traverse(&mut |operation| {
            if let (Some(page), Some((lay, state))) = (
                self.pages.get_mut(selected),
                layout.iter_mut(&mut tree.children).nth(selected),
            ) {
                page.as_widget_mut()
                    .operate(state, lay, viewport, renderer, operation);
            }
        });
    }

    fn frame_interest(&self, tree: &Tree) -> bool {
        !tree.frame_children.is_empty()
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
        let selected = self.selected;
        if let (Some(page), Some((lay, state))) = (
            self.pages.get_mut(selected),
            layout.iter_mut(&mut tree.children).nth(selected),
        ) {
            page.as_widget_mut()
                .update(state, event, lay, cursor, renderer, shell, viewport);
            state.refresh_frame_interest(page.as_widget());
        }
        tree.refresh_frame_children();
    }

    fn update_frame(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        crate::frame_routing::forward_frame_children(
            &mut self.pages,
            tree,
            event,
            layout,
            cursor,
            renderer,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        match (self.pages.get(self.selected), self.child(layout, tree)) {
            (Some(page), Some((lay, state))) => page
                .as_widget()
                .mouse_interaction(state, lay, cursor, viewport, renderer),
            _ => mouse::Interaction::default(),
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
        if let (Some(page), Some((lay, state))) =
            (self.pages.get(self.selected), self.child(layout, tree))
        {
            page.as_widget()
                .draw(state, renderer, theme, style, lay, cursor, viewport);
        }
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
        let selected = self.selected;
        match (
            self.pages.get_mut(selected),
            layout.iter_mut(&mut tree.children).nth(selected),
        ) {
            (Some(page), Some((lay, state))) => {
                page.as_widget_mut()
                    .overlay(state, lay, renderer, viewport, translation, window)
            }
            _ => Vec::new(),
        }
    }
}

impl<'a, Message: 'a> From<EnzSteadyPages<'a, Message>> for Element<'a, Message> {
    fn from(pages: EnzSteadyPages<'a, Message>) -> Self {
        pages.into_element()
    }
}
