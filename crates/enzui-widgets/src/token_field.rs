//! A text field whose text holds tokens: a file name built from words, the old
//! name and a number, a message with placeholders (macOS token fields, the
//! Finder's custom name format).
//!
//! The application keeps a [`TokenText`] and hands every [`TokenFieldEvent`]
//! to [`TokenText::update`], which also moves the focus. Text can be typed
//! before, between and after the tokens. A token is a button: pressing it
//! sends [`TokenFieldEvent::Press`], so the application can show its options;
//! its cross, Backspace after it and Delete before it remove it. Left and
//! Right pass over it, and Home and End go to the ends of the whole text.

use crate::chip_input::{ChipFlow, EdgeGuard};
use crate::field_chrome::{ChromePaint, ChromeStatus, FieldChrome};
use crate::focus_button::{FocusStatus, focus_button};
use crate::text::TextSize;
use crate::text_field::TextFieldSize;
use crate::text_field_semantics::TextFieldSemantics;
use crate::text_measure::{MeasureTypography, enz_text_measure_width};
use enzui_core::semantics::{Role, Semantics};
use enzui_theme::WeightRung;
use iced::advanced::widget::Id;
use iced::widget::{container, row, text_input};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Task};
use std::rc::Rc;

/// What a token field asks its application to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenFieldEvent {
    /// The text at this index is now this.
    Text(usize, String),
    /// The caret is in the text at this index, at this byte.
    Caret(usize, usize),
    /// Move the caret there.
    Move(usize, usize),
    /// The token at this index was pressed.
    Press(usize),
    /// Remove the token at this index.
    Remove(usize),
}

/// Text with tokens in it, and where the caret last was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenText<T> {
    /// One more than there are tokens: the text before each, and after the last.
    texts: Vec<String>,
    tokens: Vec<T>,
    caret: (usize, usize),
}

impl<T> TokenText<T> {
    /// One token with nothing around it.
    pub fn from_token(token: T) -> Self {
        Self {
            texts: vec![String::new(), String::new()],
            tokens: vec![token],
            caret: (1, 0),
        }
    }

    /// The tokens, in reading order.
    pub fn tokens(&self) -> &[T] {
        &self.tokens
    }

    /// The tokens, for changing their options.
    pub fn tokens_mut(&mut self) -> &mut [T] {
        &mut self.tokens
    }

    /// The whole text, with `write` turning each token into text.
    pub fn expand(&self, mut write: impl FnMut(&T) -> String) -> String {
        let mut out = self.texts[0].clone();
        for (token, text) in self.tokens.iter().zip(&self.texts[1..]) {
            out.push_str(&write(token));
            out.push_str(text);
        }
        out
    }

    /// Put `token` where the caret last was, and return its index. It gets a
    /// space on a side where it would otherwise touch a word or another token.
    pub fn insert(&mut self, token: T) -> usize {
        let (index, byte) = self.caret;
        let last = index == self.tokens.len();
        let before = &mut self.texts[index];
        let mut after = before.split_off(before.floor_char_boundary(byte));
        if before
            .chars()
            .next_back()
            .map_or(index > 0, char::is_alphanumeric)
        {
            before.push(' ');
        }
        if after.chars().next().map_or(!last, char::is_alphanumeric) {
            after.insert(0, ' ');
        }
        self.texts.insert(index + 1, after);
        self.tokens.insert(index, token);
        self.caret = (index + 1, 0);
        index
    }

    /// Apply `event` from the field with this `id`.
    pub fn update<Message: Send + 'static>(
        &mut self,
        event: TokenFieldEvent,
        id: &str,
    ) -> Task<Message> {
        match event {
            TokenFieldEvent::Text(index, text) => {
                if let Some(slot) = self.texts.get_mut(index) {
                    *slot = text;
                }
                Task::none()
            }
            TokenFieldEvent::Caret(index, byte) => {
                if index < self.texts.len() {
                    self.caret = (index, byte);
                }
                Task::none()
            }
            TokenFieldEvent::Move(index, byte) => {
                if index < self.texts.len() {
                    self.caret = (index, byte);
                }
                self.focus(id)
            }
            TokenFieldEvent::Press(_) => Task::none(),
            TokenFieldEvent::Remove(index) => {
                if index < self.tokens.len() {
                    let _ = self.tokens.remove(index);
                    let after = self.texts.remove(index + 1);
                    let before = &mut self.texts[index];
                    self.caret = (index, before.len());
                    // The spaces on both sides of it would add up.
                    let after = after
                        .strip_prefix(' ')
                        .filter(|_| before.ends_with(' '))
                        .unwrap_or(&after);
                    before.push_str(after);
                }
                self.focus(id)
            }
        }
    }

    /// Focus the field with this `id`, with the caret where it last was.
    pub fn focus<Message: Send + 'static>(&self, id: &str) -> Task<Message> {
        let (index, byte) = self.caret;
        let id = text_id(id, index);
        iced::widget::operation::focus(id.clone()).chain(iced::widget::operation::move_cursor_to(
            id,
            iced::advanced::text::Position {
                line: 0,
                index: byte,
            },
        ))
    }
}

/// The id of the text at `index` in the token field `id`.
fn text_id(id: &str, index: usize) -> Id {
    Id::from(format!("{id}-text-{index}"))
}

/// Gives a token's name and icon.
type Describe<'a, T> = Box<dyn Fn(&T) -> (String, &'static str) + 'a>;

/// Builder for [`enz_token_field`].
#[must_use]
pub struct EnzTokenField<'a, T, Message> {
    id: String,
    value: &'a TokenText<T>,
    describe: Describe<'a, T>,
    on_event: Rc<dyn Fn(TokenFieldEvent) -> Message + 'a>,
    on_submit: Option<Message>,
    label: String,
    placeholder: String,
    suffix: String,
    pressed: Option<usize>,
    size: TextFieldSize,
}

/// A field showing `value`. `describe` gives each token's name and icon; `id`
/// is unique in the window and is the one passed to [`TokenText::update`].
pub fn enz_token_field<'a, T, Message: Clone + 'a>(
    id: impl Into<String>,
    value: &'a TokenText<T>,
    describe: impl Fn(&T) -> (String, &'static str) + 'a,
    on_event: impl Fn(TokenFieldEvent) -> Message + 'a,
) -> EnzTokenField<'a, T, Message> {
    EnzTokenField {
        id: id.into(),
        value,
        describe: Box::new(describe),
        on_event: Rc::new(on_event),
        on_submit: None,
        label: String::new(),
        placeholder: String::new(),
        suffix: String::new(),
        pressed: None,
        size: TextFieldSize::Lg,
    }
}

impl<'a, T, Message: Clone + 'a> EnzTokenField<'a, T, Message> {
    /// The field's accessible name ("New name").
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Text shown while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Quiet text at the end of the field that isn't edited (".jpg").
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }

    /// The token whose options are on show.
    pub fn pressed(mut self, token: Option<usize>) -> Self {
        self.pressed = token;
        self
    }

    /// Sent by Enter.
    pub fn on_submit(mut self, message: Message) -> Self {
        self.on_submit = Some(message);
        self
    }

    /// The field's size tier; default large, which leaves the tokens room.
    pub fn size(mut self, size: TextFieldSize) -> Self {
        self.size = size;
        self
    }

    /// Build the field.
    pub fn into_element(self) -> Element<'a, Message> {
        let tokens = self.size.tokens();
        let count = self.value.tokens.len();
        let mut children = Vec::with_capacity(2 * count + 1);
        for (index, value) in self.value.texts.iter().enumerate() {
            children.push(self.text(index, value));
        }
        for (index, token) in self.value.tokens.iter().enumerate() {
            let (name, icon) = (self.describe)(token);
            children.push(token_view(
                name,
                icon,
                index,
                self.pressed == Some(index),
                &self.on_event,
                tokens.text_size,
            ));
        }
        let flow = ChipFlow {
            children,
            order: (0..=2 * count)
                .map(|place| {
                    if place % 2 == 0 {
                        place / 2
                    } else {
                        count + 1 + place / 2
                    }
                })
                .collect(),
            gap: 2.0,
            last_min: self.text_width(count).min(LAST_TEXT_MAX),
            lead: LEAD,
        };
        let content: Element<'a, Message> = if self.suffix.is_empty() {
            Element::new(flow)
        } else {
            row![
                container(Element::new(flow)).width(Length::Fill),
                container(
                    crate::text::enz_text(self.suffix)
                        .size_px(tokens.text_size)
                        .tone(crate::text::TextTone::Muted)
                        .into_element()
                )
                .center_y(token_height(tokens.text_size))
            ]
            .spacing(8)
            .align_y(Alignment::End)
            .into()
        };
        let field = FieldChrome::new(
            content,
            tokens.height,
            Padding::from([TOKEN_INSET, tokens.padding_x]).left(tokens.padding_x - LEAD),
            move |theme: &iced::Theme, status: ChromeStatus| {
                let palette = crate::theme_lookup::palette(theme);
                let style = crate::text_field::text_field_style(
                    &palette,
                    match status {
                        ChromeStatus::Active => text_input::Status::Active,
                        ChromeStatus::Hovered => text_input::Status::Hovered,
                        ChromeStatus::Focused => text_input::Status::Focused { is_hovered: false },
                        ChromeStatus::Inert => text_input::Status::Disabled,
                    },
                    false,
                    &tokens,
                    crate::tokens::FieldVariant::default(),
                    crate::tokens::FieldVariant::default(),
                    false,
                );
                ChromePaint {
                    background: match style.background {
                        Background::Color(color) => color,
                        _ => palette.surface,
                    },
                    border_color: style.border.color,
                    border_width: style.border.width,
                    radius: tokens.radius,
                }
            },
        )
        .height_length(Length::Shrink);
        crate::semantics_container::SemanticsContainer::new(
            field,
            Semantics::new(Role::Group).label(self.label),
        )
        .into()
    }

    /// The width that shows all of the text at `index`, and the caret after it.
    fn text_width(&self, index: usize) -> f32 {
        let lead = if index == 0 { LEAD } else { TEXT_INSET };
        let value = &self.value.texts[index];
        if value.is_empty() {
            return lead + 2.0;
        }
        let typography =
            MeasureTypography::new(TextSize::Body).pin_size_px(self.size.tokens().text_size);
        (lead + enz_text_measure_width(value, typography) + CARET_ROOM).ceil()
    }

    fn text(&self, index: usize, value: &'a str) -> Element<'a, Message> {
        let size = self.size.tokens();
        let last = self.value.texts.len() - 1;
        let lead = if index == 0 { LEAD } else { TEXT_INSET };
        let width = if index == last {
            Length::Fill
        } else {
            Length::Fixed(self.text_width(index))
        };
        let placeholder = if last == 0 {
            self.placeholder.as_str()
        } else {
            ""
        };
        let typed = Rc::clone(&self.on_event);
        let mut input = text_input(placeholder, value)
            .id(text_id(&self.id, index))
            .font(crate::text::ui_font(WeightRung::Regular))
            .size(size.text_size)
            .padding(Padding::from([TOKEN_INSET, 0.0]).left(lead))
            .width(width)
            .on_input(move |text| typed(TokenFieldEvent::Text(index, text)))
            .style(|theme: &iced::Theme, status| {
                let palette = crate::theme_lookup::palette(theme);
                text_input::Style {
                    background: Background::Color(Color::TRANSPARENT),
                    border: Border::default(),
                    ..crate::text_field::text_field_style(
                        &palette,
                        status,
                        false,
                        &TextFieldSize::Md.tokens(),
                        crate::tokens::FieldVariant::default(),
                        crate::tokens::FieldVariant::default(),
                        false,
                    )
                }
            });
        if let Some(message) = &self.on_submit {
            input = input.on_submit(message.clone());
        }
        let mut guard = EdgeGuard::new(input.into(), value);
        if index > 0 {
            guard.on_backspace = Some((self.on_event)(TokenFieldEvent::Remove(index - 1)));
            guard.on_left = Some((self.on_event)(TokenFieldEvent::Move(
                index - 1,
                self.value.texts[index - 1].len(),
            )));
        }
        if index < last {
            guard.on_delete = Some((self.on_event)(TokenFieldEvent::Remove(index)));
            guard.on_right = Some((self.on_event)(TokenFieldEvent::Move(index + 1, 0)));
        }
        if last > 0 {
            let end = self.value.texts[last].len();
            guard.on_home = Some((self.on_event)(TokenFieldEvent::Move(0, 0)));
            guard.on_end = Some((self.on_event)(TokenFieldEvent::Move(last, end)));
        }
        let moved = Rc::clone(&self.on_event);
        guard.on_caret = Some(Rc::new(move |byte| {
            moved(TokenFieldEvent::Caret(index, byte))
        }));
        guard.caret = (self.value.caret.0 == index).then_some(self.value.caret.1);
        let id = text_id(&self.id, index);
        let set = Rc::clone(&self.on_event);
        TextFieldSemantics::new(
            crate::edit_menu::edit_menu(
                Element::new(guard),
                crate::edit_menu::EditMenuOptions {
                    editable: true,
                    secure: false,
                },
            ),
            id.clone(),
            Some(id),
            Semantics::new(Role::TextInput)
                .label(self.label.clone())
                .value(value.to_owned())
                .editable(true),
        )
        .on_input(move |text| set(TokenFieldEvent::Text(index, text)))
        .into()
    }
}

impl<'a, T, Message: Clone + 'a> From<EnzTokenField<'a, T, Message>> for Element<'a, Message> {
    fn from(field: EnzTokenField<'a, T, Message>) -> Self {
        field.into_element()
    }
}

/// A token: a button with its icon and name, and a cross that removes it.
fn token_view<'a, Message: Clone + 'a>(
    name: String,
    icon: &'static str,
    index: usize,
    pressed: bool,
    on_event: &Rc<dyn Fn(TokenFieldEvent) -> Message + 'a>,
    text_size: f32,
) -> Element<'a, Message> {
    let radius = |theme: &iced::Theme| crate::theme_lookup::shape_radius(theme, |shape| shape.row);
    let height = token_height(text_size);
    let part = move |theme: &iced::Theme, status: FocusStatus| {
        let palette = crate::theme_lookup::palette(theme);
        let hover = matches!(status, FocusStatus::Hovered | FocusStatus::Pressed);
        let focused = status == FocusStatus::Focused;
        iced::widget::button::Style {
            background: hover.then(|| Background::Color(palette.accent.scale_alpha(0.16))),
            text_color: palette.text,
            border: Border {
                color: if focused {
                    palette.focus_ring
                } else {
                    Color::TRANSPARENT
                },
                width: if focused { 2.0 } else { 0.0 },
                radius: radius(theme).into(),
            },
            ..Default::default()
        }
    };
    let accent = |name: &'static str, px: f32| {
        crate::icon::enz_icon(name)
            .size(px)
            .tint_theme_tone(crate::icon::IconTone::Accent)
            .into_element()
    };
    let remove_name = enzui_core::localized!("enzui-chip-input-remove", "chip" => name.as_str());
    let open = focus_button(
        row![
            accent(icon, text_size),
            crate::text::enz_text(name.clone())
                .size_px(text_size)
                .into_element()
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        on_event(TokenFieldEvent::Press(index)),
    )
    .padding(Padding::from([0.0, 4.0]).left(8.0))
    .height(Length::Fixed(height))
    .semantics(
        Semantics::new(Role::Button)
            .label(name)
            .expanded(pressed)
            .default_action(),
    )
    .style_focus(part);
    let remove = focus_button(
        container(accent("x", text_size - 1.0)).center(Length::Fill),
        on_event(TokenFieldEvent::Remove(index)),
    )
    .padding(0)
    .width(Length::Fixed(height - 4.0))
    .height(Length::Fixed(height))
    .semantics(
        Semantics::new(Role::Button)
            .label(remove_name)
            .default_action(),
    )
    .style_focus(part);
    container(row![open, remove])
        .style(move |theme: &iced::Theme| {
            let palette = crate::theme_lookup::palette(theme);
            container::Style {
                background: Some(Background::Color(palette.accent_soft)),
                border: Border {
                    color: palette.accent,
                    width: if pressed { 1.5 } else { 0.0 },
                    radius: radius(theme).into(),
                },
                ..Default::default()
            }
        })
        .into()
}

/// Space above and below a line of text or tokens.
const TOKEN_INSET: f32 = 4.0;
/// Space between a token and the text after it.
const TEXT_INSET: f32 = 6.0;
/// What a text input keeps free after its text for the caret.
const CARET_ROOM: f32 = 6.0;
/// The widest the last text asks to be before it scrolls instead of moving to
/// a line of its own.
const LAST_TEXT_MAX: f32 = 240.0;
/// Space at the start of the field that a press can hit to type there.
const LEAD: f32 = 8.0;

fn token_height(text_size: f32) -> f32 {
    text_size + 12.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_goes_in_at_the_caret_and_leaves_the_text_around_it() {
        let mut name = TokenText::from_token("old");
        let id = "name";
        let _: Task<()> = name.update(TokenFieldEvent::Text(1, " été 2".to_owned()), id);
        let _: Task<()> = name.update(TokenFieldEvent::Caret(1, " été ".len()), id);
        assert_eq!(name.insert("number"), 1);
        assert_eq!(
            name.expand(|token| format!("<{token}>")),
            "<old> été <number> 2"
        );
        name.insert("date");
        assert_eq!(
            name.expand(|token| format!("<{token}>")),
            "<old> été <number> <date> 2"
        );
        let _: Task<()> = name.update(TokenFieldEvent::Remove(2), id);
        let _: Task<()> = name.update(TokenFieldEvent::Remove(0), id);
        assert_eq!(name.expand(|token| format!("<{token}>")), " été <number> 2");
        assert_eq!(name.caret, (0, 0));
    }
}
