//! Movement-gated wheel routing for caller-owned scroll offsets.
//!
//! Unlike `iced::widget::mouse_area::on_scroll`, this transparent wrapper only
//! captures when its callback returns a message. Callers compute that decision
//! from their current offset and extent, allowing a nested scrollable ancestor
//! to receive wheel input at an endpoint.
//!
//! A finger dragged over the content scrolls it the same way: once it travels
//! past a small slop and the callback accepts the movement, each move is
//! published as a pixel delta, and the content receives `FingerLost` and
//! nothing more of that finger.

use iced::advanced::widget::tree;
use iced::advanced::{Widget, layout, mouse, overlay, renderer, widget as widget_advanced};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector, touch};

/// A touch travels this far (logical pixels) before it scrolls.
const TOUCH_SLOP: f32 = 8.0;

/// A finger on the content: where it landed, where it last scrolled from,
/// and whether it is scrolling.
#[derive(Debug, Default)]
struct Pan {
    finger: Option<(touch::Finger, Point, Point, bool)>,
}

pub(crate) fn offset_can_move(offset: f32, max_offset: f32, wheel_delta: f32) -> bool {
    let max_offset = max_offset.max(0.0);
    let current = offset.clamp(0.0, max_offset);
    let next = (current - wheel_delta).clamp(0.0, max_offset);
    (next - current).abs() > f32::EPSILON
}

pub(crate) fn wheel_capture<'a, Message: 'a>(
    child: impl Into<Element<'a, Message>>,
    on_scroll: impl Fn(mouse::ScrollDelta) -> Option<Message> + 'a,
) -> Element<'a, Message> {
    Element::new(WheelCapture {
        child: child.into(),
        on_scroll: Box::new(on_scroll),
    })
}

struct WheelCapture<'a, Message> {
    child: Element<'a, Message>,
    on_scroll: Box<dyn Fn(mouse::ScrollDelta) -> Option<Message> + 'a>,
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for WheelCapture<'_, Message> {
    fn tag(&self) -> widget_advanced::tree::Tag {
        tree::Tag::of::<Pan>()
    }

    fn state(&self) -> widget_advanced::tree::State {
        tree::State::new(Pan::default())
    }

    fn diff(&mut self, tree: &mut widget_advanced::Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.child));
    }

    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut widget_advanced::Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) {
        self.child
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        iced::advanced::layout::pass_through(tree, 0);
    }

    fn draw(
        &self,
        tree: &widget_advanced::Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.child.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &widget_advanced::Tree,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.child.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn operate(
        &mut self,
        tree: &mut widget_advanced::Tree,
        layout: layout::Layout,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
        operation: &mut dyn widget_advanced::Operation,
    ) {
        self.child.as_widget_mut().operate(
            &mut tree.children[0],
            layout,
            viewport,
            renderer,
            operation,
        );
    }

    fn overlay<'a>(
        &'a mut self,
        tree: &'a mut widget_advanced::Tree,
        layout: layout::Layout,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'a, Message, iced::Theme, iced::Renderer>> {
        self.child.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
            window,
        )
    }

    fn frame_interest(&self, tree: &widget_advanced::Tree) -> bool {
        // Frame interest is queried before diff may have built the child tree.
        tree.children
            .first()
            .is_none_or(|child| self.child.as_widget().frame_interest(child))
    }

    fn update_frame(
        &mut self,
        tree: &mut widget_advanced::Tree,
        event: &Event,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.child.as_widget_mut().update_frame(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            shell,
            viewport,
        );
    }

    fn update(
        &mut self,
        tree: &mut widget_advanced::Tree,
        event: &Event,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if self.touch(tree, event, layout, cursor, renderer, shell, viewport) {
            return;
        }
        // Children get first refusal so nested editors retain their own wheel routing.
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            shell,
            viewport,
        );
        if shell.is_event_captured() {
            return;
        }

        let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event else {
            return;
        };
        if !cursor.is_over(layout.bounds()) {
            return;
        }

        if let Some(message) = (self.on_scroll)(*delta) {
            shell.publish(message);
            shell.capture_event();
        }
    }
}

impl<Message> WheelCapture<'_, Message> {
    /// Scrolls by touch; returns whether the event was consumed.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the widget update signature it serves"
    )]
    fn touch(
        &mut self,
        tree: &mut widget_advanced::Tree,
        event: &Event,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> bool {
        let Event::Touch(touch_event) = event else {
            return false;
        };
        let pan = tree.state.downcast_mut::<Pan>();
        match *touch_event {
            touch::Event::FingerPressed { id, position } => {
                if pan.finger.is_none() && layout.bounds().contains(position) {
                    pan.finger = Some((id, position, position, false));
                }
                false
            }
            touch::Event::FingerMoved { id, position } => {
                let Some((finger, origin, last, scrolling)) = pan.finger else {
                    return false;
                };
                if finger != id {
                    return false;
                }
                if !scrolling {
                    let travel = position - origin;
                    if travel.x.abs().max(travel.y.abs()) <= TOUCH_SLOP {
                        return false;
                    }
                    // Only a movement the content can follow takes the touch from it.
                    let delta = mouse::ScrollDelta::Pixels {
                        x: travel.x,
                        y: travel.y,
                    };
                    if (self.on_scroll)(delta).is_none() {
                        pan.finger = None;
                        return false;
                    }
                    pan.finger = Some((id, origin, position, true));
                    self.child.as_widget_mut().update(
                        &mut tree.children[0],
                        &Event::Touch(touch::Event::FingerLost { id, position }),
                        layout,
                        cursor,
                        renderer,
                        shell,
                        viewport,
                    );
                    shell.capture_event();
                    shell.keep_touch();
                    return true;
                }
                let step = position - last;
                if let Some(message) = (self.on_scroll)(mouse::ScrollDelta::Pixels {
                    x: step.x,
                    y: step.y,
                }) {
                    shell.publish(message);
                }
                pan.finger = Some((id, origin, position, true));
                shell.capture_event();
                shell.keep_touch();
                true
            }
            touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. } => {
                match pan.finger {
                    Some((finger, _, _, scrolling)) if finger == id => {
                        pan.finger = None;
                        if scrolling {
                            shell.capture_event();
                        }
                        scrolling
                    }
                    _ => false,
                }
            }
        }
    }
}
