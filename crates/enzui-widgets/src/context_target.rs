//! Transparent right-click capture surface with optional routed context-menu actions.
//!
//! Width and height default to Fill, and the resolved frame is the hit region.
//! The child updates first; a captured pointer event suppresses this target's
//! handler. Disabling the target blocks new pointer and routed requests while
//! retaining ordinary child behavior.
//!
//! Callbacks receive logical window coordinates: the pointer position for a
//! right-button press, or the frame centre for a routed request. Translation
//! comes from the last overlay traversal, so ancestors must delegate overlays;
//! a scroll and press in one event batch can use the preceding translation.
//! Mount the menu host at the page root to use these points directly.
//!
//! [`EnzContextTarget::id`] enables a separate context-menu semantics node and
//! routing carrier. [`EnzContextTarget::label`] names that affordance without
//! replacing child semantics. A routed request stays in tree state until an
//! event/frame pass dispatches it; an already armed request can still dispatch
//! through the frame path after the builder is disabled.

use iced::advanced::layout::Measure as _;
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector};

#[derive(Debug, Default)]
struct State {
    context_menu_pending: bool,
    // Overlay traversal supplies the content-to-window correction missing from update.
    translation: Vector,
    /// Phone: a finger held still on the target (finger, where it landed in window coordinates,
    /// since, menu already opened), and where it landed in the target's own coordinates
    hold: Option<(iced::touch::Finger, Point, std::time::Instant, bool)>,
    hold_at: Point,
    /// This target's identity for [`LONG_PRESS_OWNER`] (0 until first pressed)
    target_id: u64,
}

thread_local! {
    /// The innermost target under the finger owns its long press (a row's menu, not the list's
    /// background menu): presses visit parents first, so the last target to claim it wins
    static LONG_PRESS_OWNER: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
static NEXT_TARGET_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// How long a finger rests on a target before its context menu opens (Android: 400–500 ms)
const LONG_PRESS: std::time::Duration = std::time::Duration::from_millis(450);
/// How late a long press may still open its menu (a slow frame); later, the hold is stale
const STALE_HOLD: std::time::Duration = std::time::Duration::from_millis(1500);
/// How far the finger may drift and still be a long press (a scroll otherwise)
const LONG_PRESS_SLOP: f32 = 10.0;
/// The screen-edge strips the system's Back swipe starts in: the compositor takes such a touch
/// (wl_touch.cancel, which iced doesn't report), so a press there never becomes a long press
const EDGE_ZONE: f32 = 24.0;

impl State {
    /// A press still waiting for its long-press moment (the time to wake for)
    fn long_press_wake(&self) -> Option<std::time::Instant> {
        match self.hold {
            Some((_, _, since, false)) if self.owns_long_press() => Some(since + LONG_PRESS),
            _ => None,
        }
    }

    fn owns_long_press(&self) -> bool {
        self.target_id != 0 && LONG_PRESS_OWNER.with(|o| o.get()) == self.target_id
    }

    /// The held finger's context menu is due: opens it (once). Measured on the real clock: the
    /// redraw event's timestamp isn't comparable with `Instant::now()` here.
    fn long_press_due(&mut self, _frame: std::time::Instant) -> Option<Point> {
        if !self.owns_long_press() {
            return None;
        }
        let now = std::time::Instant::now();
        match self.hold.as_mut() {
            // far past due: the app was asleep (frozen in the background) while a touch it saw
            // was taken by a system gesture; the cancel is still queued behind this frame. Not a
            // long press: otherwise the menu would open by itself when the app comes back
            Some((_, _, since, false)) if now.duration_since(*since) >= LONG_PRESS + STALE_HOLD => {
                self.hold = None;
                None
            }
            Some((_, _, since, fired)) if !*fired && now.duration_since(*since) >= LONG_PRESS => {
                *fired = true;
                Some(self.hold_at)
            }
            _ => None,
        }
    }
}

/// Capture secondary-button presses within the resolved frame.
/// The lazy callback receives logical window coordinates using the most recent
/// overlay translation; ancestors must delegate overlay traversal.
pub fn enz_context_target<'a, Message, F>(
    child: impl Into<Element<'a, Message>>,
    on_right_click: F,
) -> EnzContextTarget<'a, Message>
where
    Message: 'a,
    F: Fn(Point) -> Message + 'a,
{
    EnzContextTarget {
        child: child.into(),
        on_right_click: Box::new(on_right_click),
        width: Length::Fill,
        height: Length::Fill,
        enabled: true,
        id: None,
        label: None,
    }
}

/// Capture secondary-button presses with a cloned fixed message.
pub fn enz_context_target_msg<'a, Message>(
    child: impl Into<Element<'a, Message>>,
    on_right_click: Message,
) -> EnzContextTarget<'a, Message>
where
    Message: 'a + Clone,
{
    enz_context_target(child, move |_pos| on_right_click.clone())
}

/// Builder returned by [`enz_context_target`].
#[must_use]
pub struct EnzContextTarget<'a, Message> {
    child: Element<'a, Message>,
    on_right_click: Box<dyn Fn(Point) -> Message + 'a>,
    width: Length,
    height: Length,
    enabled: bool,
    id: Option<iced::advanced::widget::Id>,
    label: Option<String>,
}

impl<'a, Message> EnzContextTarget<'a, Message> {
    /// Set the capture-frame width; defaults to [`Length::Fill`].
    /// Shrink uses the child's measured width; parent layout limits still apply.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Set the capture-frame height; defaults to [`Length::Fill`].
    /// The resolved frame, rather than the child alone, supplies hit-test bounds.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Accept new context requests when true; defaults to true.
    /// False leaves child behavior intact and offers no context-menu node or carrier.
    /// An already armed request remains in tree state and can dispatch on a frame pass.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Set the stable ID required for routed context-menu actions.
    /// Defaults to no ID, which offers no context-menu node or carrier.
    pub fn id(mut self, id: impl Into<iced::advanced::widget::Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Name the context-menu affordance; used only alongside [`Self::id`].
    /// Defaults to no name and does not replace child semantics.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for EnzContextTarget<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.child));
    }

    fn is_void(&self) -> bool {
        self.child.as_widget().is_void()
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &iced::Renderer, limits: &layout::Limits) {
        layout::frame(limits, self.size(), |limits| {
            self.child
                .as_widget_mut()
                .measure(&mut tree.children[0], renderer, limits)
        })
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
        if self.enabled
            && let Some(id) = &self.id
        {
            let semantics =
                enzui_core::semantics::Semantics::new(enzui_core::semantics::Role::Group)
                    .label_opt(self.label.clone())
                    .context_menu();
            let mut node = enzui_core::collect::SemanticsNode::new(semantics);
            operation.custom(Some(id), layout.bounds(), &mut node);
            let mut request = crate::context_menu_action::ContextMenuRequest::new(id.clone());
            operation.custom(Some(id), layout.bounds(), &mut request);
            if request.armed() {
                tree.state.downcast_mut::<State>().context_menu_pending = true;
            }
        }

        let child_layout = child_layout(layout, tree);
        self.child.as_widget_mut().operate(
            &mut tree.children[0],
            child_layout,
            viewport,
            renderer,
            operation,
        );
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
        let child_layout = child_layout(layout, tree);
        // Phone: a touch long-press is the right click. Tracked before the child sees the event, so
        // the lift that ends a long press reaches it as a cancel (no tap / open after the menu).
        if self.enabled && crate::phone::is_phone() {
            use iced::touch;
            let state = tree.state.downcast_mut::<State>();
            match event {
                // The cursor, not the event's position: scrollables translate the cursor into their
                // content, not touch positions. The start (window coordinates) is kept to measure drift.
                Event::Touch(touch::Event::FingerPressed { id, position })
                    if position.x > EDGE_ZONE && position.x < viewport.x + viewport.width - EDGE_ZONE =>
                {
                    if let Some(over) = cursor.position_over(layout.bounds()) {
                        if state.target_id == 0 {
                            state.target_id = NEXT_TARGET_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        }
                        LONG_PRESS_OWNER.with(|o| o.set(state.target_id));
                        let now = std::time::Instant::now();
                        state.hold = Some((*id, *position, now, false));
                        state.hold_at = over;
                        shell.request_redraw_at(iced::window::RedrawRequest::At(now + LONG_PRESS));
                    }
                }
                Event::Touch(touch::Event::FingerMoved { id, position }) => {
                    if state.hold.is_some_and(|(f, start, _, fired)| f == *id && !fired && start.distance(*position) > LONG_PRESS_SLOP) {
                        state.hold = None;
                    }
                }
                Event::Touch(touch::Event::FingerLifted { id, position } | touch::Event::FingerLost { id, position }) => {
                    if let Some((f, _, since, fired)) = state.hold
                        && f == *id
                    {
                        state.hold = None;
                        // held long enough but no frame came to open the menu while holding: open
                        // it now, at the lift (a lift, not a cancel)
                        let owner = state.owns_long_press();
                        let fired = fired && owner;
                        let late = owner
                            && !fired
                            && since.elapsed() >= LONG_PRESS
                            // (a lift seconds later: the app slept through it, not a long press)
                            && since.elapsed() < LONG_PRESS + STALE_HOLD
                            && matches!(event, Event::Touch(touch::Event::FingerLifted { .. }));
                        if late {
                            let translation = state.translation;
                            shell.publish((self.on_right_click)(to_window(state.hold_at, translation)));
                            shell.request_redraw();
                        }
                        if fired || late {
                            let lost = Event::Touch(touch::Event::FingerLost { id: *id, position: *position });
                            self.child.as_widget_mut().update(
                                &mut tree.children[0],
                                &lost,
                                child_layout,
                                cursor,
                                renderer,
                                shell,
                                viewport,
                            );
                            shell.capture_event();
                            return;
                        }
                    }
                }
                // Back (Alt+Left from the compositor) or any key: a held press is over
                Event::Keyboard(iced::keyboard::Event::KeyPressed { .. }) => {
                    state.hold = None;
                }
                Event::Window(iced::window::Event::RedrawRequested(now)) => {
                    if let Some(at) = state.long_press_due(*now) {
                        let translation = state.translation;
                        shell.publish((self.on_right_click)(to_window(at, translation)));
                        shell.request_redraw();
                    } else if let Some(wake) = state.long_press_wake() {
                        // an earlier "next frame" request superseded the timed one: ask again
                        shell.request_redraw_at(iced::window::RedrawRequest::At(wake));
                    }
                }
                _ => {}
            }
        }
        self.child.as_widget_mut().update(
            &mut tree.children[0],
            event,
            child_layout,
            cursor,
            renderer,
            shell,
            viewport,
        );
        crate::frame_routing::refresh_opaque_child(&self.child, tree, 0);

        if !self.enabled {
            return;
        }
        // Routed work survives child event capture; clear the latch before dispatch.
        {
            let state = tree.state.downcast_mut::<State>();
            if state.context_menu_pending {
                state.context_menu_pending = false;
                let translation = state.translation;
                let centre = to_window(layout.bounds().center(), translation);
                shell.publish((self.on_right_click)(centre));
                shell.request_redraw();
            }
        }

        if shell.is_event_captured() {
            return;
        }

        if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) = event {
            let bounds = layout.bounds();
            if let Some(position) = cursor.position_over(bounds) {
                let translation = tree.state.downcast_ref::<State>().translation;
                shell.publish((self.on_right_click)(to_window(position, translation)));
                shell.capture_event();
            }
        }
    }

    // Enabled identified targets stay routed: operate cannot refresh ancestor frame caches.
    fn frame_interest(&self, tree: &Tree) -> bool {
        (self.enabled && self.id.is_some())
            || tree.state.downcast_ref::<State>().context_menu_pending
            || tree.state.downcast_ref::<State>().hold.is_some_and(|h| !h.3)
            || crate::frame_routing::interest_opaque(tree)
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
        crate::frame_routing::forward_frame_opaque(
            &mut self.child,
            tree,
            0,
            event,
            child_layout(layout, tree),
            cursor,
            renderer,
            shell,
            viewport,
        );
        let state = tree.state.downcast_mut::<State>();
        if state.context_menu_pending {
            state.context_menu_pending = false;
            let centre = to_window(layout.bounds().center(), state.translation);
            shell.publish((self.on_right_click)(centre));
            shell.request_redraw();
        }
        if self.enabled
            && let Event::Window(iced::window::Event::RedrawRequested(now)) = event
        {
            if let Some(at) = state.long_press_due(*now) {
                let translation = state.translation;
                shell.publish((self.on_right_click)(to_window(at, translation)));
                shell.request_redraw();
            } else if let Some(wake) = state.long_press_wake() {
                shell.request_redraw_at(iced::window::RedrawRequest::At(wake));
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
        self.child.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            child_layout(layout, tree),
            cursor,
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
        self.child.as_widget().mouse_interaction(
            &tree.children[0],
            child_layout(layout, tree),
            cursor,
            viewport,
            renderer,
        )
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
        tree.state.downcast_mut::<State>().translation = translation;

        let child_layout = child_layout(layout, tree);
        self.child.as_widget_mut().overlay(
            &mut tree.children[0],
            child_layout,
            renderer,
            viewport,
            translation,
            window,
        )
    }
}

fn to_window(point: Point, translation: Vector) -> Point {
    point + translation
}

// Cached layouts may lag the frame; fall back to the wrapper layout until reconciliation.
fn child_layout(layout: Layout, tree: &Tree) -> Layout {
    layout.children(&tree.children).next().unwrap_or(layout)
}

impl<'a, Message> EnzContextTarget<'a, Message>
where
    Message: 'a,
{
    /// Finish the builder with an explicit element type for macro call sites.
    #[must_use]
    pub fn into_element(self) -> Element<'a, Message> {
        Element::from(self)
    }
}

impl<'a, Message> From<EnzContextTarget<'a, Message>> for Element<'a, Message>
where
    Message: 'a,
{
    fn from(w: EnzContextTarget<'a, Message>) -> Self {
        Element::new(w)
    }
}
