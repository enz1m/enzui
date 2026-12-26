//! The fixed-size settings window with its pages in a full-height sidebar.

use super::{
    EnzSettingsDialog, SETTINGS_WINDOW_PADDING, SettingsPage, back_control, below_pinned,
    close_button_id, footer_bar, page_rows, pane_key,
};
use crate::scroll_view::enz_scroll_view;
use iced::widget::{Space, column, container, row};
use iced::{Element, Length, Padding};

/// Widest the page sidebar grows for long page titles, in logical pixels.
const SIDEBAR_MAX_WIDTH: f32 = 280.0;
const SIDEBAR_MIN_WIDTH: f32 = 188.0;

/// The sidebar's width: the default, or as wide as its longest title needs.
fn sidebar_width(title: &str, pages: &[SettingsPage]) -> f32 {
    use crate::text_measure::{MeasureTypography, enz_text_measure_width};
    let tokens = crate::sidebar_row::SidebarRowTokens::dark();
    let mut label = MeasureTypography::new(crate::text::TextSize::Body);
    label.weight = Some(crate::sidebar_row::label_weight_for(true));
    let icon = if pages.iter().any(|page| !page.icon.is_empty()) {
        tokens.icon_size + tokens.icon_gap
    } else {
        0.0
    };
    let mut heading = MeasureTypography::new(crate::text::TextSize::Title3);
    heading.weight = Some(enzui_theme::text_defaults::weight(
        enzui_theme::WeightRung::Semibold,
    ));
    let widest = pages
        .iter()
        .map(|page| icon + enz_text_measure_width(&page.title, label))
        .fold(enz_text_measure_width(title, heading), f32::max);
    (widest + 2.0 * title_inset() + 8.0)
        .ceil()
        .clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
}

/// Where the sidebar's title starts, so it lines up with the rows' icons.
fn title_inset() -> f32 {
    crate::surface_stack::SpaceToken::Sm.px() + crate::sidebar_row::default_label_inset_x()
}

impl<'a, Message: Clone + 'a> EnzSettingsDialog<'a, Message> {
    pub(super) fn into_sidebar_surface(
        mut self,
        on_done: Option<Box<dyn Fn() -> Message + 'a>>,
    ) -> Element<'a, Message> {
        let (_, width, height) = self.panel_geometry();
        let prefix = self.id_prefix_in_force();
        let radius = self.surface_radius;
        let border = self.surface_border_width;
        let top = crate::modal_surface::close_inset(radius);
        let header_height = crate::modal_surface::close_control_size();
        let spacing = enzui_theme::text_scale::ui_px(self.content_spacing);
        let rtl = enzui_core::placement::resolve_direction(None)
            == enzui_core::placement::Direction::RightToLeft;
        let close_label =
            enzui_core::localized!("enzui-settings-dialog-close", "title" => self.title);

        let selected = self.selected_index();
        let descriptors: Vec<SettingsPage> = self.pages.iter().map(|(p, _)| p.clone()).collect();
        let on_select = self.on_select.clone();
        let (page, body) = self.pages.swap_remove(selected);

        let heading = |label: String, dialog: &Self| {
            container(dialog.title_text(label))
                .width(Length::Fill)
                .height(Length::Fixed(header_height))
                .align_y(iced::alignment::Vertical::Center)
        };

        let rail_title = heading(self.title.clone(), &self)
            .padding(Padding::ZERO.left(title_inset()).right(title_inset()));
        let rows = page_rows(&descriptors, Some(selected), &prefix, &on_select, |p| {
            !p.at_end
        });
        let mut rail = column![
            rail_title,
            enz_scroll_view(rows.height(Length::Shrink).into_element())
                .width(Length::Fill)
                .height(Length::Fill)
        ]
        .spacing(spacing - 4.0);
        if descriptors.iter().any(|p| p.at_end) {
            rail = rail.push(
                page_rows(&descriptors, Some(selected), &prefix, &on_select, |p| {
                    p.at_end
                })
                .height(Length::Shrink)
                .into_element(),
            );
        }
        let corner = (radius - border).max(0.0);
        let glass = self.material.is_some();
        let rail = container(rail)
            .width(Length::Fixed(sidebar_width(&self.title, &descriptors)))
            .height(Length::Fill)
            .padding(Padding::ZERO.top(top))
            .style(move |theme: &iced::Theme| {
                if glass {
                    return container::Style::default();
                }
                let (start, end) = if rtl { (0.0, corner) } else { (corner, 0.0) };
                container::Style {
                    background: Some(crate::theme_lookup::palette(theme).surface.into()),
                    border: iced::Border {
                        radius: iced::border::Radius {
                            top_left: start,
                            bottom_left: start,
                            top_right: end,
                            bottom_right: end,
                        },
                        ..Default::default()
                    },
                    ..Default::default()
                }
            });

        let mut header = row![].spacing(spacing).align_y(iced::Alignment::Center);
        if self.drilled_in
            && let Some(back) = self.on_back.clone()
        {
            header = header.push(back_control(back, &prefix));
        }
        header = header
            .push(heading(
                self.subpage_title
                    .clone()
                    .unwrap_or_else(|| page.title.clone()),
                &self,
            ))
            .push(Space::new().width(Length::Fixed(header_height + top)));

        let side = SETTINGS_WINDOW_PADDING;
        let body: Element<'a, Message> = if page.owns_scroll {
            container(body.realize())
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding::ZERO.right(side).bottom(side))
                .into()
        } else {
            enz_scroll_view(body.realize())
                .width(Length::Fill)
                .height(Length::Fill)
                .insets(0.0, side, 0.0, side)
                .into()
        };
        let body = below_pinned(self.pinned.take(), body, side, spacing);
        let mut pane = column![
            header.mirrored(rtl),
            // Keyed by page, so a page opens at its top instead of at the
            // scroll position of the one before it.
            crate::keyed_column::keyed_column(vec![(
                pane_key(&page.id, self.subpage_title.as_deref()),
                body,
            )])
            .width(Length::Fill)
            .height(Length::Fill)
        ]
        .spacing(spacing)
        .width(Length::Fill)
        .height(Length::Fill);
        let actions = std::mem::take(&mut self.actions);
        if !actions.is_empty() {
            pane = pane.push(
                container(footer_bar(actions, &prefix, 16.0, spacing))
                    .padding(Padding::ZERO.right(side)),
            );
        }
        let pane = container(pane).padding(if rtl {
            Padding::ZERO.top(top).right(side)
        } else {
            Padding::ZERO.top(top).left(side)
        });

        let content: Element<'a, Message> = row![rail, pane].mirrored(rtl).into();
        let mut surface = crate::modal_surface::enz_modal_surface(content)
            .material_opt(self.material)
            .grain(self.grain)
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .padding(border)
            .radius(radius)
            .border_width(border)
            .close_button_id(close_button_id(&prefix));
        if let Some(on_done) = on_done {
            surface = surface.on_dismiss(on_done).close_label(close_label);
        }
        if let Some(background) = self.surface_background {
            surface = surface.background(background);
        }
        if let Some(color) = self.surface_border {
            surface = surface.border_color(color);
        }
        surface.into_element()
    }
}
