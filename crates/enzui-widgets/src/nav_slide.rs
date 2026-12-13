//! The selected section's pill under a navigation bar's buttons, sliding to the newly selected
//! one when the section changes (iOS / Material tab bars) instead of jumping.
//!
//! Wraps the bar's row: the row's children are its buttons, the pill is drawn under the button
//! at `selected`, shaped from that button's bounds by `shape`. When `selected` changes the pill
//! moves from where it was last drawn, eased, over [`SLIDE`]; frames are asked for only while
//! it moves. A page that rebuilds its whole tree on a section change (the bar's state made anew)
//! still slides: each bar remembers where its pill was under `key`, for a moment.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Shell, Widget, mouse, overlay, renderer};
use iced::time::{Duration, Instant};
use iced::{Background, Border, Color, Element, Event, Length, Rectangle, Size, Vector, window};

/// How long the pill takes to reach the new section
pub const SLIDE: Duration = Duration::from_millis(280);

/// Wrap a navigation bar's row (its children: the sections' buttons) with the sliding pill
pub fn enz_nav_slide<'a, Message, Theme, Renderer>(
    key: &'static str,
    row: impl Into<Element<'a, Message, Theme, Renderer>>,
    selected: Option<usize>,
    shape: fn(Rectangle) -> Rectangle,
    radius: f32,
    color: impl Fn(&Theme) -> Color + 'a,
) -> NavSlide<'a, Message, Theme, Renderer> {
    NavSlide { key, content: row.into(), selected, shape, radius, color: Box::new(color) }
}

/// See the [module docs](self)
pub struct NavSlide<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    key: &'static str,
    content: Element<'a, Message, Theme, Renderer>,
    selected: Option<usize>,
    shape: fn(Rectangle) -> Rectangle,
    radius: f32,
    color: Box<dyn Fn(&Theme) -> Color + 'a>,
}

thread_local! {
    /// Each bar's last pill (by key): its section, where it was drawn, and when
    static LAST: RefCell<HashMap<&'static str, (Option<usize>, Rectangle, Instant)>> = RefCell::new(HashMap::new());
}

/// How long a bar's last pill is remembered for a bar made anew
const REMEMBER: Duration = Duration::from_millis(1500);

#[derive(Debug, Default)]
struct State {
    /// The section the pill is at (or heading to)
    selected: Option<usize>,
    /// Where the slide started (the pill as last drawn) and when (None: not yet begun: the
    /// first frame after the change sets it)
    from: Option<Rectangle>,
    start: Cell<Option<Instant>>,
    /// The pill as last drawn
    drawn: Cell<Option<Rectangle>>,
}

impl State {
    fn moving(&self) -> bool {
        self.from.is_some() && self.start.get().is_none_or(|s| s.elapsed() < SLIDE)
    }
}

fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn lerp(a: Rectangle, b: Rectangle, t: f32) -> Rectangle {
    let m = |x: f32, y: f32| x + (y - x) * t;
    Rectangle { x: m(a.x, b.x), y: m(a.y, b.y), width: m(a.width, b.width), height: m(a.height, b.height) }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for NavSlide<'_, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        // made anew right after the section changed (the page rebuilt its tree): slide from
        // where this bar's pill was
        let from = LAST.with(|l| {
            l.borrow()
                .get(self.key)
                .filter(|(sel, _, at)| *sel != self.selected && at.elapsed() < REMEMBER)
                .map(|(_, rect, _)| *rect)
        });
        tree::State::new(State { selected: self.selected, from, ..State::default() })
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
        let state = tree.state.downcast_mut::<State>();
        if state.selected != self.selected {
            // the section changed: slide from where the pill is now
            state.from = state.drawn.get();
            state.start.set(None);
            state.selected = self.selected;
            if state.from.is_some() {
                tree.raise_frame_interest();
            }
        }
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        layout::pass_through(tree, 0);
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout, viewport: &Rectangle, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, viewport, renderer, operation);
    }

    fn frame_interest(&self, tree: &Tree) -> bool {
        tree.state.downcast_ref::<State>().moving() || crate::frame_routing::interest_opaque(tree)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let state = tree.state.downcast_mut::<State>();
            if state.from.is_some() {
                let start = *state.start.get_mut().get_or_insert(*now);
                if now.saturating_duration_since(start) < SLIDE {
                    shell.request_redraw();
                } else {
                    state.from = None;
                }
            }
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, shell, viewport);
        crate::frame_routing::refresh_opaque_child(&self.content, tree, 0);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let target = self.selected.and_then(|i| layout.children(&tree.children[0].children).nth(i)).map(|b| (self.shape)(b.bounds()));
        if let Some(target) = target {
            let rect = match (state.from, state.start.get()) {
                (Some(from), Some(start)) => {
                    lerp(from, target, ease_out(start.elapsed().as_secs_f32() / SLIDE.as_secs_f32()))
                }
                // (changed, its first frame not yet come)
                (Some(from), None) => from,
                _ => target,
            };
            state.drawn.set(Some(rect));
            LAST.with(|l| {
                l.borrow_mut().insert(self.key, (self.selected, rect, Instant::now()));
            });
            renderer.fill_quad(
                renderer::Quad {
                    bounds: rect,
                    border: Border { radius: self.radius.into(), ..Default::default() },
                    ..Default::default()
                },
                Background::Color((self.color)(theme)),
            );
        } else {
            state.drawn.set(None);
        }
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation, window)
    }
}

impl<'a, Message, Theme, Renderer> From<NavSlide<'a, Message, Theme, Renderer>> for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(slide: NavSlide<'a, Message, Theme, Renderer>) -> Self {
        Element::new(slide)
    }
}
