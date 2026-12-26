//! Swiping between sibling pages with a finger (Android's ViewPager / tab swipe, iOS page
//! views): a sideways flick over a page goes to the next or previous one.
//!
//! [`page_swipe`] wraps a page. Taps and vertical scrolls go through to it untouched; a finger
//! that travels sideways (clearly more than vertically) takes over: the page gets a
//! `FingerLost` (so the row it went down on is not tapped), follows the finger a little as
//! feedback, and on lift far enough the swipe's message is published.
//!
//! Content that owns sideways drags itself never starts a page swipe: a list that scrolls
//! sideways (iced's scrollable reports it), a carousel and a slider (they call
//! [`claim_sideways_press`]), and anything wrapped in [`swipe_exempt`].
//!
//! Touch only; mouse input passes through, so desktop use is unchanged. Transparent like
//! [`crate::swallow_press`]: the page's own widget tree is the child's. The finger being followed
//! is kept per thread (one active swipe per window).

use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector, touch};

/// Sideways travel that decides the finger is swiping (before that, the page has it).
const SLOP: f32 = 28.0;
/// Sideways travel on lift that turns the page.
const TRAVEL: f32 = 72.0;
/// Vertical travel after which the finger belongs to the page (a scroll), for good.
const STRAY: f32 = 32.0;
/// How far the page follows the finger, as a share of the travel, and at most.
const FOLLOW: f32 = 0.3;
const FOLLOW_MAX: f32 = 56.0;
/// A finger held this long before it travels is a long press (a drag of an item, a selection):
/// it is never a page swipe.
const LONG_PRESS: std::time::Duration = std::time::Duration::from_millis(400);
/// A press recorded this recently was recorded during the same event dispatch (by a nested pager).
const FRESH: std::time::Duration = std::time::Duration::from_millis(30);

/// Vertical pull-down travel that dismisses a media viewer.
const DISMISS_TRAVEL: f32 = 110.0;

#[derive(Clone, Copy)]
struct Down {
    finger: touch::Finger,
    from: Point,
    /// The page's bounds: nested pagers share the thread's state, the one the finger went down
    /// on (the innermost that saw it) answers it.
    owner: Rectangle,
    sideways: bool,
    vertical: bool,
    direct: bool,
    dx: f32,
    dy: f32,
    at: std::time::Instant,
}

thread_local! {
    static DOWN: std::cell::Cell<Option<Down>> = const { std::cell::Cell::new(None) };
    /// Set by a [`swipe_exempt`] region the current press went down on.
    static EXEMPT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The fingers on the screen (and when they went down): a second finger means a pinch or a
    /// two-finger gesture, never a page swipe.
    static FINGERS: std::cell::RefCell<std::collections::BTreeMap<u64, std::time::Instant>> =
        const { std::cell::RefCell::new(std::collections::BTreeMap::new()) };
}

/// A finger held longer than this without a lift is taken as lost (a lift that never came)
const STALE_FINGER: std::time::Duration = std::time::Duration::from_secs(10);

fn note_finger(event: &Event) -> usize {
    FINGERS.with_borrow_mut(|fingers| {
        match event {
            Event::Touch(touch::Event::FingerPressed { id, .. }) => {
                fingers.retain(|_, at| at.elapsed() < STALE_FINGER);
                fingers.entry(id.0).or_insert_with(std::time::Instant::now);
            }
            Event::Touch(touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. }) => {
                fingers.remove(&id.0);
            }
            Event::Window(iced::window::Event::Unfocused) => fingers.clear(),
            _ => {}
        }
        fingers.len()
    })
}

/// Wrap a page so a sideways finger swipe publishes `on_swipe(true)` (right to left: the next
/// page) or `on_swipe(false)` (left to right: the previous one). Return `None` from `on_swipe`
/// where there is no page that way (the page then only gives a little).
pub fn page_swipe<'a, Message: 'a>(
    page: impl Into<Element<'a, Message>>,
    on_swipe: impl Fn(bool) -> Option<Message> + 'a,
) -> Element<'a, Message> {
    Element::new(PageSwipe {
        child: page.into(),
        on_swipe: Box::new(on_swipe),
        on_dismiss_down: None,
    })
}

/// Like [`page_swipe`], but also follows the finger 1:1 sideways and lets a
/// downward pull past [`DISMISS_TRAVEL`] dismiss the viewer (e.g. Photos).
pub fn page_swipe_with_dismiss<'a, Message: Clone + 'a>(
    page: impl Into<Element<'a, Message>>,
    on_swipe: impl Fn(bool) -> Option<Message> + 'a,
    on_dismiss_down: Option<Message>,
) -> Element<'a, Message> {
    Element::new(PageSwipe {
        child: page.into(),
        on_swipe: Box::new(on_swipe),
        on_dismiss_down: on_dismiss_down.map(|m| Box::new(move || m.clone()) as Box<dyn Fn() -> Message + 'a>),
    })
}

/// Mark content that handles sideways drags itself: a press on it never starts a page swipe.
pub fn swipe_exempt<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Exempt { child: content.into() })
}

/// For widgets that swipe sideways themselves (a carousel): call on a press that may start
/// their own swipe, so the page around them doesn't take it.
pub fn claim_sideways_press() {
    EXEMPT.set(true);
}

struct PageSwipe<'a, Message> {
    child: Element<'a, Message>,
    on_swipe: Box<dyn Fn(bool) -> Option<Message> + 'a>,
    on_dismiss_down: Option<Box<dyn Fn() -> Message + 'a>>,
}

struct Exempt<'a, Message> {
    child: Element<'a, Message>,
}

fn offset_for(bounds: Rectangle) -> Vector {
    match DOWN.get() {
        Some(d) if d.owner == bounds && d.sideways => {
            let x = if d.direct {
                d.dx
            } else {
                (d.dx * FOLLOW).clamp(-FOLLOW_MAX, FOLLOW_MAX)
            };
            Vector::new(x, 0.0)
        }
        Some(d) if d.owner == bounds && d.vertical => Vector::new(0.0, d.dy.max(0.0)),
        _ => Vector::ZERO,
    }
}

macro_rules! transparent_common {
    () => {
        fn tag(&self) -> iced::advanced::widget::tree::Tag {
            self.child.as_widget().tag()
        }
        fn state(&self) -> iced::advanced::widget::tree::State {
            self.child.as_widget().state()
        }
        fn diff(&mut self, tree: &mut Tree) {
            self.child.as_widget_mut().diff(tree);
        }
        fn size(&self) -> Size<Length> {
            self.child.as_widget().size()
        }
        fn is_void(&self) -> bool {
            self.child.as_widget().is_void()
        }
        fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &layout::Limits) {
            self.child.as_widget_mut().layout(tree, renderer, limits);
        }
        fn frame_interest(&self, tree: &Tree) -> bool {
            crate::frame_routing::interest_transparent(&self.child, tree)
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
            crate::frame_routing::forward_frame_transparent(
                &mut self.child,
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
            self.child.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
        }
        fn operate(
            &mut self,
            tree: &mut Tree,
            layout: Layout,
            viewport: &Rectangle,
            renderer: &iced::Renderer,
            operation: &mut dyn Operation,
        ) {
            self.child.as_widget_mut().operate(tree, layout, viewport, renderer, operation);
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
            self.child.as_widget_mut().overlay(tree, layout, renderer, viewport, translation, window)
        }
    };
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for Exempt<'_, Message> {
    transparent_common!();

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
        if let Event::Touch(touch::Event::FingerPressed { position, .. }) = event
            && layout.bounds().contains(cursor.position().unwrap_or(*position))
        {
            EXEMPT.set(true);
        }
        self.child.as_widget_mut().update(tree, event, layout, cursor, renderer, shell, viewport);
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
        self.child.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for PageSwipe<'_, Message> {
    transparent_common!();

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
        let bounds = layout.bounds();
        let mine = |d: &Down| d.owner == bounds;
        // Two fingers down: a pinch, not a swipe — stop following, start nothing
        if note_finger(event) > 1 {
            if DOWN.get().is_some_and(|d| mine(&d)) {
                let was_sideways = DOWN.get().is_some_and(|d| d.sideways);
                DOWN.set(None);
                if was_sideways {
                    shell.request_redraw();
                }
            }
            self.child.as_widget_mut().update(tree, event, layout, cursor, renderer, shell, viewport);
            return;
        }
        match event {
            Event::Touch(touch::Event::FingerPressed { id, position }) => {
                if !bounds.contains(cursor.position().unwrap_or(*position)) {
                    self.child.as_widget_mut().update(tree, event, layout, cursor, renderer, shell, viewport);
                    return;
                }
                // The innermost pager the finger is over claims it: the child goes first.
                EXEMPT.set(false);
                iced::widget::scrollable::reset_sideways_press();
                // Only a press recorded during this very dispatch (by a pager inside this one) is
                // claimed; anything older is stale (finger ids repeat, and a lift after the
                // page's bounds changed never cleared it) and must not block this press.
                let fresh = |d: &Down| d.finger == *id && d.at.elapsed() < FRESH;
                if !DOWN.get().is_some_and(|d| fresh(&d)) {
                    DOWN.set(None);
                }
                self.child.as_widget_mut().update(tree, event, layout, cursor, renderer, shell, viewport);
                // A sideways-scrolling list under the finger keeps sideways drags for itself.
                if iced::widget::scrollable::sideways_press() {
                    EXEMPT.set(true);
                }
                let claimed = DOWN.get().is_some_and(|d| fresh(&d));
                if !claimed && !EXEMPT.get() {
                    DOWN.set(Some(Down {
                        finger: *id,
                        from: *position,
                        owner: bounds,
                        sideways: false,
                        vertical: false,
                        direct: self.on_dismiss_down.is_some(),
                        dx: 0.0,
                        dy: 0.0,
                        at: std::time::Instant::now(),
                    }));
                }
                if EXEMPT.get() {
                    // An exempt region inside a nested pager: nobody outside swipes either.
                    if DOWN.get().is_some_and(|d| d.finger == *id && mine(&d)) {
                        DOWN.set(None);
                    }
                }
                return;
            }
            Event::Touch(touch::Event::FingerMoved { id, position }) => {
                if let Some(mut d) = DOWN.get()
                    && d.finger == *id
                    && mine(&d)
                {
                    let (dx, dy) = (position.x - d.from.x, position.y - d.from.y);
                    if d.sideways {
                        d.dx = dx;
                        DOWN.set(Some(d));
                        shell.request_redraw();
                        shell.capture_event();
                        return;
                    }
                    if d.vertical {
                        d.dy = dy;
                        DOWN.set(Some(d));
                        shell.request_redraw();
                        shell.capture_event();
                        return;
                    }
                    if self.on_dismiss_down.is_some() && dy > SLOP && dy > dx.abs() * 1.25 && d.at.elapsed() <= LONG_PRESS {
                        d.vertical = true;
                        d.dy = dy;
                        DOWN.set(Some(d));
                        let lost = Event::Touch(touch::Event::FingerLost { id: *id, position: *position });
                        self.child.as_widget_mut().update(tree, &lost, layout, cursor, renderer, shell, viewport);
                        shell.request_redraw();
                        shell.capture_event();
                        return;
                    }
                    if dy.abs() > STRAY || d.at.elapsed() > LONG_PRESS {
                        DOWN.set(None);
                    } else if dx.abs() > SLOP && dx.abs() > dy.abs() * 1.5 {
                        d.sideways = true;
                        d.dx = dx;
                        DOWN.set(Some(d));
                        // The page lets go of the finger: no tap, no scroll.
                        let lost = Event::Touch(touch::Event::FingerLost { id: *id, position: *position });
                        self.child.as_widget_mut().update(tree, &lost, layout, cursor, renderer, shell, viewport);
                        shell.request_redraw();
                        shell.capture_event();
                        return;
                    }
                }
            }
            Event::Touch(touch::Event::FingerLifted { id, position }) => {
                if let Some(d) = DOWN.get()
                    && d.finger == *id
                    && mine(&d)
                {
                    DOWN.set(None);
                    if d.sideways {
                        let dx = position.x - d.from.x;
                        if dx.abs() >= TRAVEL
                            && let Some(message) = (self.on_swipe)(dx < 0.0)
                        {
                            shell.publish(message);
                        }
                        shell.request_redraw();
                        shell.capture_event();
                        return;
                    }
                    if d.vertical {
                        let dy = position.y - d.from.y;
                        if dy >= DISMISS_TRAVEL
                            && let Some(dismiss) = self.on_dismiss_down.as_ref()
                        {
                            shell.publish(dismiss());
                        }
                        shell.request_redraw();
                        shell.capture_event();
                        return;
                    }
                }
            }
            Event::Touch(touch::Event::FingerLost { id, .. }) => {
                if let Some(d) = DOWN.get()
                    && d.finger == *id
                    && mine(&d)
                {
                    DOWN.set(None);
                    if d.sideways || d.vertical {
                        shell.request_redraw();
                        return;
                    }
                }
            }
            _ => {}
        }
        self.child.as_widget_mut().update(tree, event, layout, cursor, renderer, shell, viewport);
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
        let offset = offset_for(layout.bounds());
        if offset == Vector::ZERO {
            self.child.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
            return;
        }
        use iced::advanced::Renderer as _;
        let bounds = layout.bounds();
        renderer.with_layer(bounds, |renderer| {
            renderer.with_translation(offset, |renderer| {
                self.child.as_widget().draw(tree, renderer, theme, style, layout, mouse::Cursor::Unavailable, viewport);
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_follows_only_its_own_sideways_finger() {
        let owner = Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0));
        let other = Rectangle::new(Point::new(0.0, 100.0), Size::new(100.0, 100.0));
        DOWN.set(Some(Down { finger: touch::Finger(1), from: Point::ORIGIN, owner, sideways: false, vertical: false, direct: false, dx: 40.0, dy: 0.0, at: std::time::Instant::now() }));
        assert_eq!(offset_for(owner), Vector::ZERO);
        DOWN.set(Some(Down { finger: touch::Finger(1), from: Point::ORIGIN, owner, sideways: true, vertical: false, direct: false, dx: 40.0, dy: 0.0, at: std::time::Instant::now() }));
        assert_eq!(offset_for(owner), Vector::new(12.0, 0.0));
        assert_eq!(offset_for(other), Vector::ZERO);
        DOWN.set(Some(Down { finger: touch::Finger(1), from: Point::ORIGIN, owner, sideways: true, vertical: false, direct: false, dx: -1000.0, dy: 0.0, at: std::time::Instant::now() }));
        assert_eq!(offset_for(owner), Vector::new(-FOLLOW_MAX, 0.0));
        DOWN.set(Some(Down { finger: touch::Finger(1), from: Point::ORIGIN, owner, sideways: false, vertical: true, direct: true, dx: 0.0, dy: 90.0, at: std::time::Instant::now() }));
        assert_eq!(offset_for(owner), Vector::new(0.0, 90.0));
        DOWN.set(None);
    }
}
