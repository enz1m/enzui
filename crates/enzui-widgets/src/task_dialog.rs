//! A small window for one task or one question: a title, what it is about, the
//! content and its buttons.
//!
//! Use it for a step with an end, such as adding an account from Settings or
//! deciding what happens to a file that already exists. Host it over whatever
//! the user came from with [`EnzTaskDialog::into_host`]: the window below stays
//! where it was, dimmed, and is there again when the task ends. A page that is
//! only a deeper level of settings, with nothing to finish or cancel, belongs in
//! [`crate::settings_dialog`] instead.
//!
//! The title, text, content and buttons share both edges. Content that doesn't
//! fit the window scrolls between the title and the buttons, which stay in
//! view; the scroll area reaches the dialog's edges, so neither its scrollbar
//! nor a field's focus ring is cut. The buttons are arranged by
//! [`crate::dialog_actions`].
//!
//! There is no close button by default, since a task has a named way out such
//! as Cancel. Add one with [`EnzTaskDialog::on_close`] where nothing else ends
//! the dialog.

use crate::dialog_actions::{DialogAction, enz_dialog_actions};
use crate::enz_text::{TextSize, TextTone, enz_text};
use crate::modal_host::{EnzModalHost, ModalHostEvent};
use crate::scroll_view::enz_scroll_view;
use crate::surface_stack::SpaceToken;
use iced::widget::{column, container};
use iced::{Element, Length, Padding};

/// Default dialog width in logical pixels.
pub const DEFAULT_WIDTH: f32 = 420.0;

/// Room a focus ring needs inside a scroll area's top and bottom edge.
pub(crate) const RING_ROOM: f32 = 4.0;

/// Builder for a titled dialog with buttons. See the module docs.
#[must_use]
pub struct EnzTaskDialog<'a, Message> {
    title: String,
    subtitle: Option<String>,
    leading: Option<Element<'a, Message>>,
    content: Option<Element<'a, Message>>,
    actions: Vec<DialogAction<Message>>,
    width: f32,
    on_close: Option<Message>,
}

/// Create a 420 px wide dialog named `title`.
pub fn enz_task_dialog<'a, Message: Clone + 'a>(
    title: impl Into<String>,
) -> EnzTaskDialog<'a, Message> {
    EnzTaskDialog {
        title: title.into(),
        subtitle: None,
        leading: None,
        content: None,
        actions: Vec::new(),
        width: DEFAULT_WIDTH,
        on_close: None,
    }
}

impl<'a, Message: Clone + 'a> EnzTaskDialog<'a, Message> {
    /// Say in a line or two what the dialog is about.
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        let text = text.into();
        self.subtitle = (!text.is_empty()).then_some(text);
        self
    }

    /// Show `picture` before the title, such as a small preview of the file the
    /// dialog is about.
    pub fn leading(mut self, picture: impl Into<Element<'a, Message>>) -> Self {
        self.leading = Some(picture.into());
        self
    }

    /// Set the content between the title and the buttons. It reports its
    /// natural height and brings no scroll view of its own.
    pub fn content(mut self, content: impl Into<Element<'a, Message>>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Add a button; see [`crate::dialog_actions`].
    pub fn action(mut self, action: DialogAction<Message>) -> Self {
        self.actions.push(action);
        self
    }

    /// Set the width in logical pixels at the default text size. Larger text
    /// widens the dialog; a narrower window narrows it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = enzui_core::metrics::FiniteNonNeg::new_or(width, self.width).get();
        self
    }

    /// Show a close button that sends `message`.
    pub fn on_close(mut self, message: Message) -> Self {
        self.on_close = Some(message);
        self
    }

    /// Build the dialog's surface for a host the app already has, such as a
    /// [`crate::modal_host::DialogStack`]. The host handles Escape and focus.
    #[must_use]
    pub fn into_surface(self) -> Element<'a, Message> {
        let edge = SpaceToken::Space9.px();
        let closable = self.on_close.is_some();
        // Named, so that focus can bring a field into view.
        let scroll_id = iced::advanced::widget::Id::from(format!("task-dialog-{}", self.title));
        let mut heading = column![
            enz_text(self.title)
                .size(TextSize::Title3)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                .lines(3)
                .heading(enzui_core::semantics::HeadingLevel::Page)
                .into_element()
        ]
        .spacing(SpaceToken::Xs.px())
        .width(Length::Fill);
        if let Some(subtitle) = self.subtitle {
            heading = heading.push(
                enz_text(subtitle)
                    .size(TextSize::Callout)
                    .tone(TextTone::Muted)
                    .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                    .into_element(),
            );
        }
        let heading: Element<'a, Message> = match self.leading {
            Some(picture) => iced::widget::row![picture, heading]
                .spacing(SpaceToken::Md.px())
                .align_y(iced::Alignment::Center)
                .into(),
            None => heading.into(),
        };
        // The title keeps clear of the close button; the rest runs below it.
        let close_room = if closable {
            crate::modal_surface::close_control_size()
        } else {
            0.0
        };
        let heading = container(heading)
            .width(Length::Fill)
            .padding(Padding::ZERO.left(edge).right(edge + close_room));
        let actions = (!self.actions.is_empty()).then(|| {
            container(enz_dialog_actions(self.actions))
                .width(Length::Fill)
                .padding(Padding::ZERO.horizontal(edge))
                .into()
        });
        let content: Element<'a, Message> = match (self.content, actions) {
            (None, None) => heading.into(),
            (None, Some(actions)) => column![heading, actions].spacing(edge).into(),
            (Some(body), actions) => {
                let body = enz_scroll_view(body)
                    .id(scroll_id)
                    .width(Length::Fill)
                    .height(Length::Shrink)
                    .insets(edge, edge, RING_ROOM, RING_ROOM);
                crate::capped_dialog_body::enz_capped_dialog_body(
                    vec![heading.into()],
                    body,
                    actions.into_iter().collect(),
                    SpaceToken::Lg.px() - RING_ROOM,
                    f32::INFINITY,
                )
                .into_element()
            }
        };
        let surface = crate::modal_surface::enz_modal_surface(content)
            .padding(0.0)
            .padding_top(edge)
            .padding_bottom(edge)
            .width(Length::Fill.max(enzui_theme::text_scale::ui_px(self.width)));
        match self.on_close {
            Some(message) => surface.on_dismiss(move || message.clone()),
            None => surface,
        }
        .into_element()
    }

    /// Show the dialog over `background`. `on_event` receives Escape, a press
    /// outside and Tab, as for [`crate::modal_host::enz_modal_host`].
    pub fn into_host(
        self,
        background: impl Into<Element<'a, Message>>,
        on_event: impl Fn(ModalHostEvent) -> Message + 'a,
    ) -> EnzModalHost<'a, Message> {
        let label = self.title.clone();
        crate::modal_host::enz_modal_host(background, Some(self.into_surface()), on_event)
            .label(label)
    }
}
