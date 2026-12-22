//! What one file, or another item, is: its picture on top, its name, and tabs
//! with the details below.
//!
//! Changing tabs changes only what is below them. The picture, the name and
//! the tabs keep their place and the dialog keeps its height, since the page
//! area is as tall as its tallest page ([`crate::steady_pages`]). In a low
//! window the picture shrinks first and then the pages scroll.
//!
//! The item's name is the dialog's title, so nothing repeats that these are its
//! properties. Each page is a natural-height column of rows, such as
//! [`crate::labeled_content`] and [`crate::preferences_row`], in a card as wide
//! as the dialog's content. Buttons that belong to one page go in that page.

use crate::enz_text::{TextAlign, TextSize, TextTone, enz_text};
use crate::file_preview::EnzFilePreview;
use crate::scroll_view::enz_scroll_view;
use crate::steady_pages::enz_steady_pages;
use crate::surface_stack::SpaceToken;
use crate::view_switcher::{SwitcherPage, enz_view_switcher};
use iced::widget::{column, container};
use iced::{Alignment, Element, Length, Padding, Size};

/// Default dialog width in logical pixels.
pub const DEFAULT_WIDTH: f32 = 420.0;
/// Below this window height the picture shrinks.
pub const LOW_WINDOW: f32 = 560.0;

/// Builder for a properties dialog. See the module docs.
#[must_use]
pub struct EnzPropertiesDialog<'a, Message> {
    name: String,
    summary: Option<String>,
    preview: EnzFilePreview,
    pages: Vec<(SwitcherPage, Element<'a, Message>)>,
    selected: usize,
    on_select: Box<dyn Fn(usize) -> Message + 'a>,
    window: Size,
    width: f32,
    on_close: Option<(Message, Option<iced::advanced::widget::Id>)>,
    id_prefix: String,
}

/// Create a dialog named `name` for a window of `window` size. `on_select`
/// receives the index of a chosen tab.
pub fn enz_properties_dialog<'a, Message: Clone + 'a>(
    name: impl Into<String>,
    preview: EnzFilePreview,
    window: Size,
    on_select: impl Fn(usize) -> Message + 'a,
) -> EnzPropertiesDialog<'a, Message> {
    EnzPropertiesDialog {
        name: name.into(),
        summary: None,
        preview,
        pages: Vec::new(),
        selected: 0,
        on_select: Box::new(on_select),
        window,
        width: DEFAULT_WIDTH,
        on_close: None,
        id_prefix: "enz-properties".to_owned(),
    }
}

impl<'a, Message: Clone + 'a> EnzPropertiesDialog<'a, Message> {
    /// Set the line under the name, such as "JPEG image · 43.7 kB".
    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        let summary = summary.into();
        self.summary = (!summary.is_empty()).then_some(summary);
        self
    }

    /// Add a tab with a stable `id`. A single page shows no tabs.
    pub fn page(
        mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        page: impl Into<Element<'a, Message>>,
    ) -> Self {
        self.pages.push((SwitcherPage::new(id, title), page.into()));
        self
    }

    /// Select a page by index; defaults to the first.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    /// Set the width in logical pixels at the default text size. Larger text
    /// widens the dialog; a narrower window narrows it.
    pub fn width(mut self, width: f32) -> Self {
        self.width = enzui_core::metrics::FiniteNonNeg::new_or(width, self.width).get();
        self
    }

    /// Show the close button, which sends `message`; `id` names it for focus.
    pub fn on_close(mut self, message: Message, id: Option<iced::advanced::widget::Id>) -> Self {
        self.on_close = Some((message, id));
        self
    }

    /// Namespace the tabs' ids; give coexisting dialogs different prefixes.
    pub fn id_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.id_prefix = prefix.into();
        self
    }

    /// Build the dialog's surface for the app's modal host.
    #[must_use]
    pub fn into_surface(self) -> Element<'a, Message> {
        let edge = SpaceToken::Space9.px();
        let low = self.window.height > 0.0 && self.window.height < LOW_WINDOW;
        let (height, icon) = if low { (56.0, 40.0) } else { (112.0, 72.0) };
        let selected = if self.selected < self.pages.len() {
            self.selected
        } else {
            0
        };
        let preview = self
            .preview
            .height(height)
            .icon_size(icon)
            .into_element::<Message>();
        // Clear of the close button in the corner.
        let preview = container(preview)
            .padding(Padding::ZERO.horizontal(crate::modal_surface::close_control_size()));
        let mut name = column![
            enz_text(self.name)
                .size(TextSize::Title3)
                .align(TextAlign::Center)
                .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
                .lines(2)
                .heading(enzui_core::semantics::HeadingLevel::Page)
                .full_width()
                .into_element()
        ]
        .spacing(SpaceToken::Xxs.px())
        .width(Length::Fill);
        if let Some(summary) = self.summary {
            name = name.push(
                enz_text(summary)
                    .size(TextSize::Callout)
                    .tone(TextTone::Muted)
                    .align(TextAlign::Center)
                    .single_line_elided()
                    .full_width()
                    .into_element(),
            );
        }
        let mut head = column![preview, name]
            .spacing(SpaceToken::Md.px())
            .width(Length::Fill)
            .align_x(Alignment::Center);
        let (tabs, pages): (Vec<_>, Vec<_>) = self.pages.into_iter().unzip();
        if tabs.len() > 1 {
            head = head.push(
                enz_view_switcher(tabs, selected, self.on_select)
                    .tab_id_prefix(self.id_prefix)
                    .into_element(),
            );
        }
        let head = container(head)
            .width(Length::Fill)
            .padding(Padding::ZERO.horizontal(edge));
        // One card for every page, so its edges stay put as well; a page that
        // doesn't fit scrolls inside it.
        let pages = pages
            .into_iter()
            .map(|page| {
                enz_scroll_view(page)
                    .width(Length::Fill)
                    .height(Length::Shrink)
                    .insets(0.0, 0.0, SpaceToken::Xs.px(), SpaceToken::Xs.px())
                    .into_element()
            })
            .collect();
        let card = crate::row_card::card_surface(enz_steady_pages(pages, selected)).into_element();
        let card = container(card)
            .width(Length::Fill)
            .padding(Padding::ZERO.horizontal(edge).bottom(edge));
        let content = crate::capped_dialog_body::enz_capped_dialog_body(
            vec![head.into()],
            card,
            Vec::new(),
            SpaceToken::Lg.px(),
            f32::INFINITY,
        )
        .into_element();
        let mut surface = crate::modal_surface::enz_modal_surface(content)
            .padding(0.0)
            .padding_top(edge)
            .width(Length::Fill.max(enzui_theme::text_scale::ui_px(self.width)));
        if let Some((message, id)) = self.on_close {
            surface = surface.on_dismiss(move || message.clone());
            if let Some(id) = id {
                surface = surface.close_button_id(id);
            }
        }
        surface.into_element()
    }
}
