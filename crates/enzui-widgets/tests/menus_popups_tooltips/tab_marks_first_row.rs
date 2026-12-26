//! A list of rows that Tab reaches starts on its first row, so Enter works
//! without an arrow key. Focus that came another way marks no row.

use enzui_core::menu_model::MenuEntryModel;
use enzui_widgets::menu::{EnzMenuItem, enz_menu};
use iced::keyboard::key::Named;
use iced_test::simulator;

#[test]
fn tab_starts_on_the_first_row() {
    let entered = |by_tab: bool| {
        let menu = ["First", "Second"].into_iter().fold(
            enz_menu::<&'static str>().inline().roving_self(true),
            |menu, label| {
                let entry = MenuEntryModel::command(label, label);
                menu.push_item(EnzMenuItem::from_entry(entry, Some(label)))
            },
        );
        let mut ui = simulator(menu);
        if by_tab {
            let _ = ui.tap_key(Named::Tab);
        }
        let _ = ui.tap_key(Named::Enter);
        ui.into_messages().collect::<Vec<_>>()
    };
    assert_eq!(entered(true), ["First"]);
    assert!(entered(false).is_empty());
}
