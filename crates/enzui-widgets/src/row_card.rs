//! Settings rows in one filled card, with a line between them.
//!
//! The card's edges are the page's edges, so a heading above it and a note
//! below it line up with it without padding of their own. The rows bring their
//! own padding, as [`crate::preferences_row`] and [`crate::labeled_content`] do.
//!
//! [`enz_row_section`] adds the heading and the note, and [`enz_row_page`] stacks
//! the sections of a page.
//!
//! Use [`crate::preferences_group`] for rows under a title without a fill.

use crate::divider::enz_divider;
use crate::semantics_container::SemanticsContainer;
use crate::surface::{EnzSurface, SurfaceTone, enz_surface};
use crate::surface_stack::SpaceToken;
use crate::text::{TextSize, TextTone, enz_text};
use enzui_core::semantics::{Role, Semantics};
use iced::widget::{column, container};
use iced::{Element, Length};

/// Stack `rows` in a card as wide as its parent. Each row has a key of its own,
/// so a row's switch, menu or focus stays with it when a row above it goes.
pub fn enz_row_card<'a, Message: Clone + 'a, Key: Copy + PartialEq + 'static>(
    rows: impl IntoIterator<Item = (Key, Element<'a, Message>)>,
) -> Element<'a, Message> {
    // The line starts where a settings row's label does.
    let inset = crate::preferences_row::PreferencesRowTokens::default().padding_x;
    let rows = rows.into_iter().enumerate().map(|(index, (key, row))| {
        let line: Element<'a, Message> = if index > 0 {
            enz_divider().into_element()
        } else {
            iced::widget::Space::new().into()
        };
        let line = container(line).width(Length::Fill).padding([0.0, inset]);
        (key, column![line, row].width(Length::Fill).into())
    });
    card_surface(iced::widget::keyed_column(rows).width(Length::Fill))
        .padding([SpaceToken::Xs.px(), 0.0])
        .into_element()
}

/// Space between the sections of an [`enz_row_page`], in logical pixels.
const SECTION_GAP: f32 = 20.0;

/// A titled part of a settings page: a title, its card and a note below it.
/// Create with [`enz_row_section`].
pub struct EnzRowSection<'a, Message> {
    title: Option<String>,
    note: Option<String>,
    content: Element<'a, Message>,
}

/// Put a title above and a note below `content`, usually an [`enz_row_card`].
#[must_use]
pub fn enz_row_section<'a, Message>(
    content: impl Into<Element<'a, Message>>,
) -> EnzRowSection<'a, Message> {
    EnzRowSection {
        title: None,
        note: None,
        content: content.into(),
    }
}

impl<'a, Message: 'a> EnzRowSection<'a, Message> {
    /// The section's title, which also names the group for screen readers.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A muted note below the content.
    #[must_use]
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Render the section.
    pub fn into_element(self) -> Element<'a, Message> {
        let mut group = Semantics::new(Role::Group);
        let mut section = column![].spacing(SpaceToken::Sm.px()).width(Length::Fill);
        if let Some(title) = self.title {
            group = group.label(title.clone());
            section = section.push(enz_text(title).size(TextSize::Headline));
        }
        section = section.push(self.content);
        if let Some(note) = self.note {
            section = section.push(enz_text(note).size(TextSize::Caption).tone(TextTone::Muted));
        }
        SemanticsContainer::new(section, group).into()
    }
}

impl<'a, Message: 'a> From<EnzRowSection<'a, Message>> for Element<'a, Message> {
    fn from(section: EnzRowSection<'a, Message>) -> Self {
        section.into_element()
    }
}

/// Stack a settings page's sections with equal space between them.
pub fn enz_row_page<'a, Message: 'a>(
    sections: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    column(sections)
        .spacing(SECTION_GAP)
        .width(Length::Fill)
        .into()
}

/// The card's fill and corners, shared with other content that sits in one.
pub(crate) fn card_surface<'a, Message: Clone + 'a>(
    content: impl Into<Element<'a, Message>>,
) -> EnzSurface<'a, Message> {
    enz_surface(content)
        .fill_width()
        .tone(SurfaceTone::SurfaceAlt)
        .radius_resolved(|theme| {
            crate::theme_lookup::shape_radius(theme, |shape| shape.card).into()
        })
}
