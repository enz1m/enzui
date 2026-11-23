//! Two-finger pinch for touch screens (phone): [`enz_pinch_area`] wraps content (a page, a
//! picture) and reports the pinch as a scale relative to where the two fingers landed.
//!
//! One finger passes straight through to the content (it scrolls / taps as before). When a second
//! finger lands inside the area, the content is told the first finger is gone (`FingerLost`, so a
//! scroll in progress stops where it is) and both fingers belong to the pinch until one lifts.
//! The wrapper shares the content's tree node; the gesture's few bytes live in a thread-local
//! (one pinch at a time on a touch screen).

use iced::advanced::{Shell, layout, mouse, overlay, renderer, widget as widget_advanced};
use iced::advanced::widget::Widget;
use iced::touch;
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// What the pinch is doing
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PinchEvent {
    /// A second finger landed: the pinch begins (scale 1)
    Start,
    /// The fingers moved
    Change {
        /// The distance between the fingers relative to where they landed (2.0 = spread twice
        /// as far)
        scale: f32,
        /// The point between them (window coordinates)
        center: Point,
    },
    /// A finger lifted: the pinch is over
    End,
}

#[derive(Default)]
struct PinchState {
    fingers: BTreeMap<u64, Point>,
    start: Option<f32>,
    /// When a pinch ended: the pointer events emulated from its fingers are swallowed while it
    /// lasts and briefly after (their release would otherwise act as a tap, e.g. raising the
    /// on-screen keyboard). Time-bound, so a platform that emulates nothing never loses a later tap.
    ended: Option<std::time::Instant>,
}

thread_local! {
    static STATE: RefCell<PinchState> = RefCell::new(PinchState::default());
}

fn spread(fingers: &BTreeMap<u64, Point>) -> Option<(f32, Point)> {
    let mut it = fingers.values();
    let (a, b) = (it.next()?, it.next()?);
    let d = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
    Some((d, Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)))
}

/// Wrap `content` so a two-finger pinch on it is reported through `on_pinch`
pub fn enz_pinch_area<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    on_pinch: impl Fn(PinchEvent) -> Message + 'a,
) -> Element<'a, Message> {
    enz_pinch_area_with_view(content, on_pinch, None)
}

/// A pinch shown before the content itself zooms: what was at `from` (window coordinates) is
/// drawn at `to`, `scale` times as large (the content's own pixels, scaled on the GPU)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinchView {
    /// How much larger the content is drawn
    pub scale: f32,
    /// The point between the fingers as they landed
    pub from: Point,
    /// Where that point is drawn now (the point between the fingers)
    pub to: Point,
}

/// [`enz_pinch_area`] that also draws its content through `view` (a smooth pinch for content
/// that zooms only in steps or slowly, e.g. a web page: draw the pinch, zoom once at the end)
pub fn enz_pinch_area_with_view<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
    on_pinch: impl Fn(PinchEvent) -> Message + 'a,
    view: Option<PinchView>,
) -> Element<'a, Message> {
    Element::new(PinchArea { child: content.into(), on_pinch: Box::new(on_pinch), view })
}

struct PinchArea<'a, Message> {
    child: Element<'a, Message>,
    on_pinch: Box<dyn Fn(PinchEvent) -> Message + 'a>,
    view: Option<PinchView>,
}

impl<Message: Clone> Widget<Message, iced::Theme, iced::Renderer> for PinchArea<'_, Message> {
    fn tag(&self) -> widget_advanced::tree::Tag {
        self.child.as_widget().tag()
    }

    fn state(&self) -> widget_advanced::tree::State {
        self.child.as_widget().state()
    }

    fn diff(&mut self, tree: &mut widget_advanced::Tree) {
        self.child.as_widget_mut().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn layout(&mut self, tree: &mut widget_advanced::Tree, renderer: &iced::Renderer, limits: &layout::Limits) {
        self.child.as_widget_mut().layout(tree, renderer, limits);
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
        let Some(view) = self.view.filter(|v| v.scale.is_finite() && v.scale > 0.0) else {
            self.child.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
            return;
        };
        use iced::advanced::Renderer as _;
        let transformation = iced::Transformation::translate(view.to.x, view.to.y)
            * iced::Transformation::scale(view.scale)
            * iced::Transformation::translate(-view.from.x, -view.from.y);
        let bounds = layout.bounds();
        renderer.with_layer(bounds, |renderer| {
            renderer.with_transformation(transformation, |renderer| {
                self.child.as_widget().draw(tree, renderer, theme, style, layout, cursor, &bounds);
            });
        });
    }

    fn mouse_interaction(
        &self,
        tree: &widget_advanced::Tree,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.child.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn operate(
        &mut self,
        tree: &mut widget_advanced::Tree,
        layout: layout::Layout,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
        operation: &mut dyn widget_advanced::Operation,
    ) {
        self.child.as_widget_mut().operate(tree, layout, viewport, renderer, operation);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut widget_advanced::Tree,
        layout: layout::Layout,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        self.child.as_widget_mut().overlay(tree, layout, renderer, viewport, translation, window)
    }

    fn frame_interest(&self, tree: &widget_advanced::Tree) -> bool {
        self.child.as_widget().frame_interest(tree)
    }

    fn update_frame(
        &mut self,
        tree: &mut widget_advanced::Tree,
        event: &Event,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.child.as_widget_mut().update_frame(tree, event, layout, cursor, renderer, shell, viewport);
    }

    fn update(
        &mut self,
        tree: &mut widget_advanced::Tree,
        event: &Event,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        // the pointer the fingers of a pinch emulate is the pinch's too, up to its release
        if let Event::Mouse(mouse_event) = event {
            let swallow = STATE.with(|cell| {
                let st = cell.borrow();
                let pinching = st.start.is_some()
                    || st.ended.is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(400));
                pinching
                    && matches!(
                    mouse_event,
                    mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_) | mouse::Event::CursorMoved { .. }
                )
            });
            if swallow {
                shell.capture_event();
                return;
            }
        }
        if let Event::Touch(touch_event) = event {
            // what the pinch makes of this event: None = the content's
            let outcome = STATE.with(|cell| {
                let mut st = cell.borrow_mut();
                match *touch_event {
                    touch::Event::FingerPressed { id, position } => {
                        if !bounds.contains(position) {
                            return None;
                        }
                        st.fingers.insert(id.0, position);
                        if st.fingers.len() == 2 && st.start.is_none() {
                            let (d, _) = spread(&st.fingers)?;
                            st.start = Some(d.max(1.0));
                            st.ended = None;
                            // the first finger leaves the content (its scroll stops there)
                            let first = st.fingers.iter().find(|(k, _)| **k != id.0).map(|(k, p)| (*k, *p));
                            return Some((Some(PinchEvent::Start), first));
                        }
                        None
                    }
                    touch::Event::FingerMoved { id, position } => {
                        if !st.fingers.contains_key(&id.0) {
                            return None;
                        }
                        st.fingers.insert(id.0, position);
                        let start = st.start?;
                        let (d, center) = spread(&st.fingers)?;
                        Some((Some(PinchEvent::Change { scale: d / start, center }), None))
                    }
                    touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. } => {
                        st.fingers.remove(&id.0);
                        if st.start.is_some() {
                            if st.fingers.is_empty() {
                                st.start = None;
                                st.ended = Some(std::time::Instant::now());
                            }
                            // the rest of the gesture (the other finger lifting) is still ours
                            return Some((
                                (st.fingers.len() == 1).then_some(PinchEvent::End),
                                None,
                            ));
                        }
                        None
                    }
                }
            });
            if let Some((pinch, lost)) = outcome {
                if let Some((first, at)) = lost {
                    let lost = Event::Touch(touch::Event::FingerLost { id: touch::Finger(first), position: at });
                    self.child.as_widget_mut().update(tree, &lost, layout, cursor, renderer, shell, viewport);
                }
                if let Some(p) = pinch {
                    shell.publish((self.on_pinch)(p));
                }
                shell.capture_event();
                return;
            }
        }
        self.child.as_widget_mut().update(tree, event, layout, cursor, renderer, shell, viewport);
    }
}
