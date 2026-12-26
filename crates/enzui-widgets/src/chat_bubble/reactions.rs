//! Reactions resting on a bubble's lower edge, inside the bubble's own layer.

use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Size, Vector};

/// Lays `reactions` over the lower edge of a bubble and reserves the part that hangs below it.
///
/// Unlike a floating layer, the reactions scroll, clip and stack with the message.
pub(super) struct Reactions<'a, Message> {
    children: Vec<Element<'a, Message>>,
    overhang: f32,
    /// The bubble keeps the trailing edge, so the reactions take the leading one.
    trailing_bubble: bool,
}

impl<'a, Message> Reactions<'a, Message> {
    pub(super) fn new(
        bubble: Element<'a, Message>,
        reactions: Element<'a, Message>,
        overhang: f32,
        trailing_bubble: bool,
    ) -> Self {
        Self {
            children: vec![bubble, reactions],
            overhang,
            trailing_bubble,
        }
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for Reactions<'_, Message> {
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &layout::Limits) {
        let limits = limits.loose();
        for (child, state) in self.children.iter_mut().zip(&mut tree.children) {
            child.as_widget_mut().layout(state, renderer, &limits);
        }
        let (bubble, reactions) = (tree.children[0].size, tree.children[1].size);
        let width = bubble.width.max(reactions.width);
        let height = (bubble.height + self.overhang).max(reactions.height);
        let (bubble_x, reactions_x) = if self.trailing_bubble {
            (width - bubble.width, 0.0)
        } else {
            (0.0, width - reactions.width)
        };
        tree.children[0].translation = Vector::new(bubble_x, 0.0);
        tree.children[1].translation = Vector::new(reactions_x, height - reactions.height);
        tree.size = Size::new(width, height);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds(), viewport);
        operation.traverse(&mut |operation| {
            for (child, (lay, state)) in self
                .children
                .iter_mut()
                .zip(layout.iter_mut(&mut tree.children))
            {
                child
                    .as_widget_mut()
                    .operate(state, lay, viewport, renderer, operation);
            }
        });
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
        let mut cursor = cursor;
        for (child, (lay, state)) in self
            .children
            .iter_mut()
            .zip(layout.iter_mut(&mut tree.children))
            .rev()
        {
            let covered = cursor.is_over(lay.bounds());
            child
                .as_widget_mut()
                .update(state, event, lay, cursor, renderer, shell, viewport);
            if shell.is_event_captured() {
                return;
            }
            if covered {
                cursor = cursor.levitate();
            }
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
        for (child, (lay, state)) in self.children.iter().zip(layout.iter(&tree.children)) {
            child
                .as_widget()
                .draw(state, renderer, theme, style, lay, cursor, viewport);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.children
            .iter()
            .zip(layout.iter(&tree.children))
            .rev()
            .find(|(_, (lay, _))| cursor.is_over(lay.bounds()))
            .map(|(child, (lay, state))| {
                child
                    .as_widget()
                    .mouse_interaction(state, lay, cursor, viewport, renderer)
            })
            .unwrap_or_default()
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
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
            window,
        )
    }
}

impl<'a, Message: 'a> From<Reactions<'a, Message>> for Element<'a, Message> {
    fn from(reactions: Reactions<'a, Message>) -> Self {
        Element::new(reactions)
    }
}
