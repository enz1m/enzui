//! A menu that fits its content is as wide as its longest row, also when that
//! row is below the edge of a low window.

use enzui_core::menu_model::MenuEntryModel;
use enzui_widgets::menu::{EnzMenuItem, enz_menu};
use iced_test::Simulator;

#[test]
fn a_low_window_does_not_narrow_a_menu() {
    let shortcut_edge = |height: f32| {
        let rows = (1..12)
            .map(|row| format!("Row {row}"))
            .chain(["The longest row of this menu is its last".to_owned()]);
        let menu = rows.fold(enz_menu::<()>().hug_content(true), |menu, label| {
            let entry = MenuEntryModel::command(label.clone(), label).shortcut("Ctrl+X");
            menu.push_item(EnzMenuItem::from_entry(entry, None))
        });
        let mut ui: Simulator<'_, ()> =
            Simulator::with_size(iced::Settings::default(), (800.0, height), menu);
        let bounds = ui.find("Ctrl+X").expect("the first row").bounds();
        bounds.x + bounds.width
    };
    assert_eq!(shortcut_edge(120.0), shortcut_edge(900.0));
}
