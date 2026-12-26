//! An explicit side inset is the sidebar toggle's whole distance from the edge.

use enzui_widgets::app_shell::{SIDEBAR_TOGGLE_ID, ShellLayout, ShellTokens, enz_app_shell};
use enzui_widgets::nav_split::{NavSplitState, SidebarPreference};
use iced::advanced::widget::Id;
use iced::advanced::widget::operation::{Focusable, Operation};
use iced::{Element, Rectangle, Size};
use iced_test::runtime::user_interface::{Cache, UserInterface};

struct Find(Option<Rectangle>);

impl Operation for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, _state: &mut dyn Focusable) {
        if id == Some(&Id::new(SIDEBAR_TOGGLE_ID)) {
            self.0 = Some(bounds);
        }
    }
}

#[test]
fn a_flush_shell_adds_nothing_to_an_explicit_toggle_inset() {
    let mut renderer = crate::pinned_test_renderer::renderer();
    let view: Element<'_, NavSplitState> = enz_app_shell(|| iced::widget::Space::new().into())
        .layout(ShellLayout::FloatingTitlebarSidebar)
        .tokens(ShellTokens::default().edge_inset(0.0))
        .state(NavSplitState {
            preference: SidebarPreference::Hidden,
            ..NavSplitState::new()
        })
        .sidebar(|| iced::widget::Space::new().into())
        .on_sidebar_state(|state| state)
        .sidebar_toggle_side_inset(11.0)
        .into_element();
    let mut ui = UserInterface::build(
        view,
        Size::new(1100.0, 700.0),
        Cache::default(),
        &mut renderer,
    );
    let mut find = Find(None);
    ui.operate(&renderer, &mut find);
    assert_eq!(find.0.map(|bounds| bounds.x), Some(11.0));
}
