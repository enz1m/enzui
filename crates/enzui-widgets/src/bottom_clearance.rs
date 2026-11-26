//! Room at the end of a page for something floating over its bottom (a phone's floating tab
//! bar): the page still scrolls under it, and its last row can scroll clear of it.
//!
//! Decided at layout time, so it reaches exactly the page under the bar:
//!
//! - [`offer`] wraps the page: while the page lays out, it offers the height of the floating
//!   thing (measured by [`measure`] on the previous layout).
//! - The enzUI scroll containers ([`crate::scroll_view`], [`crate::scroll_column`],
//!   [`crate::virtual_list`], [`crate::virtual_grid`]) end their content with a [`spacer`] and
//!   wrap themselves in a [`scope`]: the first scroller inside the page takes the offer (its spacer
//!   grows to it); scrollers nested inside it, dialogs and sheets (laid out on their own) get none.
//!
//! Nothing is offered outside a floating bar's page, so every spacer is 0 there (desktop, the
//! solid bar).

use std::cell::Cell;
use std::rc::Rc;

use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Size, Vector};

thread_local! {
    /// The clearance on offer to the next scroller laid out (0: none)
    static OFFER: Cell<f32> = const { Cell::new(0.0) };
    /// The last height [`measure`] saw (views are rebuilt each update: a new slot starts from it)
    static LAST_MEASURED: Cell<f32> = const { Cell::new(0.0) };
}

/// The height the last [`measure`] laid out (0 before any)
#[must_use]
pub fn last_measured() -> f32 {
    LAST_MEASURED.get()
}

/// A shared height, set at layout by one widget and read by another
pub type Slot = Rc<Cell<f32>>;

/// A new, empty [`Slot`]
#[must_use]
pub fn slot() -> Slot {
    Rc::new(Cell::new(0.0))
}

/// Wrap a page: while it lays out, the first scroller inside it may take `height` px of room at
/// its end (`height` is read at layout time, see [`measure`])
pub fn offer<'a, Message: 'a>(page: impl Into<Element<'a, Message>>, height: Slot) -> Element<'a, Message> {
    Element::new(Wrap { child: page.into(), slot: height, role: Role::Offer })
}

/// Wrap the floating thing: its laid-out height (plus `gap`) is written to `height`
pub fn measure<'a, Message: 'a>(floating: impl Into<Element<'a, Message>>, height: Slot) -> Element<'a, Message> {
    Element::new(Wrap { child: floating.into(), slot: height, role: Role::Measure })
}

/// Wrap a scroller whose content ends with [`spacer`]`(slot)`: it takes the offer on layout
pub fn scope<'a, Message: 'a>(scroller: impl Into<Element<'a, Message>>, slot: Slot) -> Element<'a, Message> {
    Element::new(Wrap { child: scroller.into(), slot, role: Role::Scope })
}

/// The room at a scroller's end: as tall as its [`scope`] took (0 unless under a floating bar)
pub fn spacer<'a, Message: 'a>(slot: Slot) -> Element<'a, Message> {
    Element::new(Spacer { slot })
}

#[derive(Clone, Copy)]
enum Role {
    Offer,
    Measure,
    Scope,
}

struct Wrap<'a, Message> {
    child: Element<'a, Message>,
    slot: Slot,
    role: Role,
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for Wrap<'_, Message> {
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
        match self.role {
            Role::Offer => {
                // the floating thing's height and a little air above it
                let h = self.slot.get();
                let before = OFFER.replace(if h > 0.0 { h + 8.0 } else { 0.0 });
                self.child.as_widget_mut().layout(tree, renderer, limits);
                OFFER.set(before);
            }
            Role::Measure => {
                self.child.as_widget_mut().layout(tree, renderer, limits);
                self.slot.set(tree.size.height);
                LAST_MEASURED.set(tree.size.height);
            }
            Role::Scope => {
                // taken: nothing nested inside this scroller gets it; restored for siblings
                let offered = OFFER.replace(0.0);
                self.slot.set(offered);
                self.child.as_widget_mut().layout(tree, renderer, limits);
                OFFER.set(offered);
            }
        }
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
        crate::frame_routing::forward_frame_transparent(&mut self.child, tree, event, layout, cursor, renderer, shell, viewport);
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
        self.child.as_widget_mut().update(tree, event, layout, cursor, renderer, shell, viewport);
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
}

struct Spacer {
    slot: Slot,
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for Spacer {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(0.0), Length::Shrink)
    }
    fn layout(&mut self, tree: &mut Tree, _renderer: &iced::Renderer, limits: &layout::Limits) {
        tree.size = layout::atomic(limits, Length::Fixed(0.0), Length::Fixed(self.slot.get().max(0.0)));
    }
    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut iced::Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        _layout: Layout,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }
}
