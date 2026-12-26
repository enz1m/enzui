//! The buttons at the bottom of a dialog.
//!
//! With room, `leading` actions sit at the start edge and the others at the
//! end edge, in the order they were added. When the labels no longer fit on
//! one line, as in a narrow window or with large text, the same buttons become
//! equal-width cells, two to a row, and one to a row when even two don't fit.
//! No label is cut and no button leaves the dialog.
//!
//! Give a leading action a filled kind such as [`ButtonKind::Secondary`]: its
//! edge then lines up with the text and fields above it, where a quiet
//! button's label would look indented.
//!
//! Tab order follows reading order. Use [`DialogAction::id`] to give the safe
//! choice the first focus.

use crate::button::{ButtonKind, ButtonSize, enz_button};
use crate::enz_responsive::enz_responsive;
use crate::enz_text::TextSize;
use crate::keyed_row::keyed_row;
use crate::surface_stack::SpaceToken;
use crate::text_measure::{MeasureTypography, enz_text_measure_width};
use iced::widget::{Space, column};
use iced::{Element, Length, Size};

/// One dialog button: its label, what it does and how it looks.
#[derive(Debug, Clone)]
#[must_use]
pub struct DialogAction<Message> {
    label: String,
    message: Message,
    kind: ButtonKind,
    enabled: bool,
    leading: bool,
    id: Option<iced::advanced::widget::Id>,
}

/// Create an enabled [`ButtonKind::Secondary`] action at the end edge.
pub fn dialog_action<Message>(label: impl Into<String>, message: Message) -> DialogAction<Message> {
    DialogAction {
        label: label.into(),
        message,
        kind: ButtonKind::Secondary,
        enabled: true,
        leading: false,
        id: None,
    }
}

impl<Message> DialogAction<Message> {
    /// Select the button's look; defaults to [`ButtonKind::Secondary`].
    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    /// Whether the button can be pressed; defaults to true.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Put the button at the start edge, apart from the answers.
    pub fn leading(mut self) -> Self {
        self.leading = true;
        self
    }

    /// Set the button's focus and accessibility id.
    pub fn id(mut self, id: iced::advanced::widget::Id) -> Self {
        self.id = Some(id);
        self
    }

    fn natural_width(&self) -> f32 {
        let size = ButtonSize::default().tokens();
        let typography = MeasureTypography::new(TextSize::Body)
            .pin_size_px(size.text_size)
            .weight(enzui_theme::text_defaults::weight(
                enzui_theme::WeightRung::Semibold,
            ));
        (enz_text_measure_width(&self.label, typography) + 2.0 * size.padding_x).ceil()
    }

    fn button<'a>(&self, width: Length) -> Element<'a, Message>
    where
        Message: Clone + 'a,
    {
        let mut button = enz_button(self.label.clone(), self.message.clone())
            .kind(self.kind)
            .enabled(self.enabled)
            .width(width)
            .wrap(width == Length::Fill);
        if let Some(id) = &self.id {
            button = button.id(id.clone());
        }
        button.into_element()
    }
}

/// How the buttons are arranged at one width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrangement {
    Line,
    Cells(usize),
}

fn arrangement(widths: &[f32], available: f32, gap: f32) -> Arrangement {
    let widest = widths.iter().copied().fold(0.0, f32::max);
    let line: f32 = widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
    if !available.is_finite() || line <= available {
        Arrangement::Line
    } else if widths.len() > 1 && 2.0 * widest + gap <= available {
        Arrangement::Cells(2)
    } else {
        Arrangement::Cells(1)
    }
}

/// Buttons by label, so that one taking another's place in the next step of a
/// task doesn't fade from the other's colour.
fn keyed<'a, Message: Clone + 'a>(
    actions: &[DialogAction<Message>],
    width: Length,
) -> Vec<(String, Element<'a, Message>)> {
    actions
        .iter()
        .map(|action| (format!("action-{}", action.label), action.button(width)))
        .collect()
}

/// The dialog's buttons, arranged for the width they are given.
pub fn enz_dialog_actions<'a, Message: Clone + 'a>(
    actions: Vec<DialogAction<Message>>,
) -> Element<'a, Message> {
    if actions.is_empty() {
        return Space::new().into();
    }
    // Reading order: what sits at the start edge comes first.
    let (mut ordered, trailing): (Vec<_>, Vec<_>) =
        actions.into_iter().partition(|action| action.leading);
    let leading = ordered.len();
    ordered.extend(trailing);
    let gap = SpaceToken::Sm.px();
    let widths: Vec<f32> = ordered.iter().map(DialogAction::natural_width).collect();
    enz_responsive(move |size: Size| -> Element<'a, Message> {
        let rtl = enzui_core::placement::resolve_direction(None)
            == enzui_core::placement::Direction::RightToLeft;
        match arrangement(&widths, size.width, gap) {
            Arrangement::Line => {
                let mut line = keyed(&ordered, Length::Shrink);
                // The spacer sits between two gaps, so it gives one back.
                let space = Space::new().width(Length::Fill).into();
                line.insert(leading, ("space".to_owned(), space));
                keyed_row(line)
                    .spacing(gap)
                    .width(Length::Fill)
                    .mirrored(rtl)
                    .into()
            }
            Arrangement::Cells(across) => {
                let mut rows = column![].spacing(gap).width(Length::Fill);
                // An odd button out takes a row of its own, at the top.
                let odd = ordered.len() % across;
                let (first, rest) = ordered.split_at(odd);
                for chunk in std::iter::once(first)
                    .filter(|first| !first.is_empty())
                    .chain(rest.chunks(across))
                {
                    let line = keyed_row(keyed(chunk, Length::Fill));
                    rows = rows.push(line.spacing(gap).width(Length::Fill).mirrored(rtl));
                }
                rows.into()
            }
        }
    })
    .width(Length::Fill)
    .height(Length::Shrink)
    .into_element()
}
