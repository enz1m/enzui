//! Settings rows in one filled card, with a line between them.
//!
//! The card's edges are the page's edges, so a heading above it and a note
//! below it line up with it without padding of their own. The rows bring their
//! own padding, as [`crate::preferences_row`] and [`crate::labeled_content`] do.
//!
//! Use [`crate::preferences_group`] for rows under a title without a fill.

use crate::divider::enz_divider;
use crate::surface::{EnzSurface, SurfaceTone, enz_surface};
use crate::surface_stack::SpaceToken;
use iced::widget::{column, container};
use iced::{Element, Length};

/// Stack `rows` in a card as wide as its parent. Each row has a key of its own,
/// so a row's switch, menu or focus stays with it when a row above it goes.
pub fn enz_row_card<'a, Message: Clone + 'a, Key: Copy + PartialEq + 'static>(
    rows: impl IntoIterator<Item = (Key, Element<'a, Message>)>,
) -> Element<'a, Message> {
    let rows = rows.into_iter().enumerate().map(|(index, (key, row))| {
        let line: Element<'a, Message> = if index > 0 {
            enz_divider().into_element()
        } else {
            iced::widget::Space::new().into()
        };
        let line = container(line)
            .width(Length::Fill)
            .padding([0.0, SpaceToken::Md.px()]);
        (key, column![line, row].width(Length::Fill).into())
    });
    card_surface(iced::widget::keyed_column(rows).width(Length::Fill))
        .padding([SpaceToken::Xs.px(), 0.0])
        .into_element()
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
