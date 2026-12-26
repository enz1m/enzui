//! What a file looks like, for any file: its picture when there is one, or its
//! type's icon.
//!
//! [`enz_file_preview`] fits a thumbnail into a fixed-height area without
//! cropping or enlarging it, and centres the type's icon for a file without a
//! thumbnail (text, archives, folders, unknown types). The area's size never
//! depends on the file, so a thumbnail that arrives late moves nothing.
//!
//! [`enz_file_card`] adds a heading and up to two lines of details below the
//! preview, or beside it where little width is available.
//! [`enz_file_comparison`] puts two cards side by side, or stacks them in a
//! narrow window, to choose between two files.
//!
//! The app supplies the thumbnail and the words; nothing here reads a file.

use crate::enz_responsive::enz_responsive;
use crate::enz_text::{TextSize, TextTone, enz_text};
use crate::file_icon::{FileIconQuery, enz_file_icon};
use crate::icon::IconSource;
use crate::image::{EnzImageFit, enz_image_handle};
use crate::surface_stack::SpaceToken;
use iced::border::Radius;
use iced::widget::image::Handle;
use iced::widget::{column, container, row};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Size};

/// Preview height above a card's text, in logical pixels.
pub const CARD_PREVIEW_HEIGHT: f32 = 96.0;
/// Preview width beside a card's text, in logical pixels.
pub const CARD_PREVIEW_WIDTH: f32 = 88.0;
/// Below this width a comparison stacks its cards; it grows with the text size.
pub const COMPARISON_BREAKPOINT: f32 = 380.0;

const CARD_PREVIEW_HEIGHT_BESIDE: f32 = 72.0;
const CARD_ICON: f32 = 56.0;
const CARD_ICON_BESIDE: f32 = 40.0;
const PICTURE_RADIUS: f32 = 4.0;

/// Builder for a file's picture or type icon. See the module docs.
#[derive(Debug, Clone)]
#[must_use]
pub struct EnzFilePreview {
    query: FileIconQuery,
    thumbnail: Option<Handle>,
    icon: Option<IconSource>,
    themed: bool,
    icon_size: f32,
    height: Length,
    width: Length,
    inset: f32,
}

/// Preview the file `query` describes. Without a thumbnail it shows the
/// type's icon at 64 px in an area 112 px high.
pub fn enz_file_preview(query: FileIconQuery) -> EnzFilePreview {
    EnzFilePreview {
        query,
        thumbnail: None,
        icon: None,
        themed: true,
        icon_size: 64.0,
        height: Length::Fixed(112.0),
        width: Length::Fill,
        inset: 0.0,
    }
}

impl EnzFilePreview {
    /// Show this picture instead of the icon; `None` keeps the icon.
    pub fn thumbnail(mut self, thumbnail: Option<Handle>) -> Self {
        self.thumbnail = thumbnail;
        self
    }

    /// Draw this icon instead of the type's, such as a folder's own; `None`
    /// keeps the type's.
    pub fn icon(mut self, icon: Option<IconSource>) -> Self {
        self.icon = icon;
        self
    }

    /// Whether the icon uses the icon theme's artwork (default) or the
    /// bundled glyph.
    pub fn themed(mut self, themed: bool) -> Self {
        self.themed = themed;
        self
    }

    /// Set the icon's size in logical pixels.
    pub fn icon_size(mut self, px: f32) -> Self {
        self.icon_size = enzui_core::metrics::FiniteNonNeg::new_or(px, self.icon_size).get();
        self
    }

    /// Set the area's height; defaults to 112 px.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Set the area's width; defaults to filling its parent.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Keep a picture this far from the area's edges; defaults to 0.
    pub fn inset(mut self, px: f32) -> Self {
        self.inset = enzui_core::metrics::FiniteNonNeg::new_or(px, self.inset).get();
        self
    }

    /// Consume the builder and produce the widget tree. The preview is
    /// decorative: name the file in text beside it.
    #[must_use]
    pub fn into_element<'a, Message: 'a>(self) -> Element<'a, Message> {
        let (content, inset): (Element<'a, Message>, f32) = match self.thumbnail {
            Some(handle) => (
                enz_image_handle(handle)
                    .fit(EnzImageFit::ScaleDown)
                    .radius(PICTURE_RADIUS)
                    .hug_picture()
                    .into_element(),
                self.inset,
            ),
            None => (
                match self.icon {
                    Some(icon) => icon.into_element(self.icon_size),
                    None => enz_file_icon(self.query)
                        .themed(self.themed)
                        .size(self.icon_size)
                        .into_element(),
                },
                0.0,
            ),
        };
        container(content)
            .width(self.width)
            .height(self.height)
            .padding(inset)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    }
}

impl<'a, Message: 'a> From<EnzFilePreview> for Element<'a, Message> {
    fn from(preview: EnzFilePreview) -> Self {
        preview.into_element()
    }
}

/// Builder for a file's preview with a heading and details. See the module docs.
#[derive(Debug, Clone)]
#[must_use]
pub struct EnzFileCard {
    preview: EnzFilePreview,
    heading: String,
    details: Vec<String>,
}

/// Create a card headed by where the file is or what it is, such as
/// "Already in Downloads".
pub fn enz_file_card(heading: impl Into<String>, preview: EnzFilePreview) -> EnzFileCard {
    EnzFileCard {
        preview,
        heading: heading.into(),
        details: Vec::new(),
    }
}

impl EnzFileCard {
    /// Add a line of details; an empty one is skipped. The first is in the
    /// text colour, the rest are muted.
    pub fn detail(mut self, line: impl Into<String>) -> Self {
        let line = line.into();
        if !line.is_empty() {
            self.details.push(line);
        }
        self
    }

    /// Build the card with the preview above the text, or beside it.
    fn arranged<'a, Message: 'a>(self, beside: bool) -> Element<'a, Message> {
        let name = std::iter::once(self.heading.as_str())
            .chain(self.details.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(", ");
        let mut lines = column![
            enz_text(self.heading)
                .size(TextSize::Headline)
                .single_line_elided()
                .into_element()
        ]
        .spacing(2)
        .width(Length::Fill);
        for (index, line) in self.details.into_iter().enumerate() {
            let line = enz_text(line).single_line_elided();
            lines = lines.push(if index == 0 {
                line.size(TextSize::Callout).into_element()
            } else {
                line.size(TextSize::Footnote)
                    .tone(TextTone::Muted)
                    .into_element()
            });
        }
        let text = container(lines).width(Length::Fill).padding(Padding::from([
            SpaceToken::Space3.px(),
            if beside { 0.0 } else { SpaceToken::Md.px() },
        ]));
        let rtl = enzui_core::placement::resolve_direction(None)
            == enzui_core::placement::Direction::RightToLeft;
        let radius = enzui_theme::text_defaults::shape_radius(|shape| shape.card);
        let body: Element<'a, Message> = if beside {
            row![
                self.preview
                    .width(CARD_PREVIEW_WIDTH)
                    .height(CARD_PREVIEW_HEIGHT_BESIDE)
                    .icon_size(CARD_ICON_BESIDE)
                    .inset(SpaceToken::Sm.px())
                    .into_element(),
                text,
            ]
            .align_y(Alignment::Center)
            .mirrored(rtl)
            .width(Length::Fill)
            .into()
        } else {
            let well = container(
                self.preview
                    .width(Length::Fill)
                    .height(CARD_PREVIEW_HEIGHT)
                    .icon_size(CARD_ICON)
                    .inset(SpaceToken::Sm.px())
                    .into_element(),
            )
            .style(move |theme: &iced::Theme| container::Style {
                background: Some(Background::Color(
                    crate::theme_lookup::palette(theme).overlay_hover(),
                )),
                border: Border {
                    radius: Radius::default().top(radius),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                ..container::Style::default()
            });
            column![well, text].width(Length::Fill).into()
        };
        let card = crate::surface::enz_surface(body)
            .fill_width()
            .tone(crate::surface::SurfaceTone::SurfaceAlt)
            .radius(radius)
            .into_element();
        crate::semantics_container::SemanticsContainer::new(
            card,
            enzui_core::semantics::Semantics::new(enzui_core::semantics::Role::Group).label(name),
        )
        .into()
    }

    /// Build the card with its preview above the text.
    #[must_use]
    pub fn into_element<'a, Message: 'a>(self) -> Element<'a, Message> {
        self.arranged(false)
    }
}

impl<'a, Message: 'a> From<EnzFileCard> for Element<'a, Message> {
    fn from(card: EnzFileCard) -> Self {
        card.into_element()
    }
}

/// Two file cards side by side, or stacked with their previews beside the text
/// below [`COMPARISON_BREAKPOINT`].
pub fn enz_file_comparison<'a, Message: 'a>(
    first: EnzFileCard,
    second: EnzFileCard,
) -> Element<'a, Message> {
    let gap = SpaceToken::Md.px();
    enz_responsive(move |size: Size| -> Element<'a, Message> {
        let rtl = enzui_core::placement::resolve_direction(None)
            == enzui_core::placement::Direction::RightToLeft;
        if size.width < enzui_theme::text_scale::ui_px(COMPARISON_BREAKPOINT) {
            column![
                first.clone().arranged::<Message>(true),
                second.clone().arranged::<Message>(true),
            ]
            .spacing(SpaceToken::Sm.px())
            .into()
        } else {
            row![
                container(first.clone().arranged::<Message>(false)).width(Length::Fill),
                container(second.clone().arranged::<Message>(false)).width(Length::Fill),
            ]
            .spacing(gap)
            .mirrored(rtl)
            .into()
        }
    })
    .width(Length::Fill)
    .height(Length::Shrink)
    .into_element()
}
