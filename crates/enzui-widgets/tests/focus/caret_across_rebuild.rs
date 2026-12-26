//! Typing goes on where it was when a message above the field comes or goes.

use enzui_widgets::app_shell::enz_app_shell;
use enzui_widgets::secure_field::enz_secure_field;
use enzui_widgets::text_area::enz_text_area;
use enzui_widgets::text_field::enz_text_field;
use iced::advanced::graphics::core::shell::Waker;
use iced::advanced::shell::Bus;
use iced::advanced::widget::{Id, operation};
use iced::keyboard::{self, Key, Location, Modifiers, key};
use iced::widget::{column, text, text_editor};
use iced::{Element, Event, Size, mouse, window};
use iced_test::runtime::user_interface::{Cache, UserInterface};

#[derive(Debug, Clone)]
enum Msg {
    Typed(String),
    Reveal,
}

fn view(value: &str, secure: bool, message: bool) -> Element<'_, Msg> {
    enz_app_shell(move || {
        let field: Element<'_, Msg> = if secure {
            enz_secure_field(value, Msg::Typed, false, Msg::Reveal)
                .id(Id::new("field"))
                .into_element()
        } else {
            enz_text_field("Name", "", value, Msg::Typed)
                .id(Id::new("field"))
                .into_element()
        };
        let mut page = column![];
        if message {
            page = page.push(text("Try again"));
        }
        page.push(column![field]).into()
    })
    .into_element()
}

fn press(typed: &str) -> Event {
    let key = Key::Character(typed.into());
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        text: Some(typed.into()),
        repeat: false,
    })
}

#[test]
fn a_note_stays_focused_when_a_message_comes_or_goes() {
    let mut renderer = crate::pinned_test_renderer::renderer();
    let mut cache = Cache::default();
    let mut note = text_editor::Content::new();
    for (i, typed) in ["a", "b", "c"].into_iter().enumerate() {
        let mut messages = Bus::new();
        {
            let note = &note;
            let mut ui = UserInterface::build(
                enz_app_shell(move || {
                    let mut page = column![];
                    if i % 2 == 0 {
                        page = page.push(text("Try again"));
                    }
                    let area = enz_text_area(note, |action| action).id(Id::new("note"));
                    page.push(column![area.into_element()]).into()
                })
                .into_element(),
                Size::new(400.0, 300.0),
                cache,
                &mut renderer,
            );
            if i == 0 {
                let mut focus = operation::focusable::focus::<()>(Id::new("note"));
                ui.operate(&renderer, &mut focus);
            }
            let _ = ui.update(
                &window::Headless,
                &Waker::noop(),
                &[press(typed)],
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut messages,
            );
            cache = ui.into_cache();
        }
        for action in messages.drain_messages() {
            let _ = note.perform(action);
        }
    }
    assert_eq!(note.text().trim_end(), "abc");
}

#[test]
fn typing_continues_when_a_message_comes_or_goes() {
    for secure in [false, true] {
        let mut renderer = crate::pinned_test_renderer::renderer();
        let mut cache = Cache::default();
        let mut value = String::new();
        for (i, typed) in ["é", "b", "c", "d"].into_iter().enumerate() {
            let mut ui = UserInterface::build(
                view(&value, secure, i % 2 == 0),
                Size::new(400.0, 300.0),
                cache,
                &mut renderer,
            );
            if i == 0 {
                let mut focus = operation::focusable::focus::<()>(Id::new("field"));
                ui.operate(&renderer, &mut focus);
            }
            let mut messages = Bus::new();
            for event in [
                Event::Window(window::Event::RedrawRequested(std::time::Instant::now())),
                press(typed),
            ] {
                let _ = ui.update(
                    &window::Headless,
                    &Waker::noop(),
                    &[event],
                    mouse::Cursor::Unavailable,
                    &mut renderer,
                    &mut messages,
                );
            }
            cache = ui.into_cache();
            for message in messages.drain_messages() {
                if let Msg::Typed(new) = message {
                    value = new;
                }
            }
        }
        assert_eq!(value, "ébcd", "secure: {secure}");
    }
}
