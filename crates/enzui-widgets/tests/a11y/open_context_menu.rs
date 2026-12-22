//! A row keeps its context-menu node while a window-level host shows its menu.

use enzui_core::collect::SemanticsCollector;
use enzui_core::context_menu::{InvocationKind, Point};
use enzui_core::menu_model::{MenuEntryModel, MenuModel};
use enzui_widgets::context_menu_host::{
    ContextMenuState, derive_context_menu_id, enz_context_menu_host,
};
use iced::advanced::widget::{Id, Operation};
use iced::{Element, Size};
use iced_test::runtime::user_interface::{Cache, UserInterface};

type Renderer = iced_test::renderer::Renderer;

#[test]
fn an_open_menu_leaves_its_id_to_the_row_that_invoked_it() {
    let model = MenuModel::new(vec![MenuEntryModel::command("open", "Open")]);
    let closed = ContextMenuState::default();
    let mut open = ContextMenuState::default();
    open.open(InvocationKind::Pointer(Point::new(10.0, 10.0)));

    let row = Id::new("row");
    let inner: Element<'_, ()> =
        enz_context_menu_host(iced::widget::text("Row"), &model, &closed, |_| ())
            .invoker(row.clone())
            .label("Row")
            .into_element();
    let window: Element<'_, ()> = enz_context_menu_host(inner, &model, &open, |_| ())
        .invoker(row.clone())
        .label("Row actions")
        .into_element();

    let mut renderer = iced_test::futures::futures::executor::block_on(
        <Renderer as iced::advanced::renderer::Headless>::new(
            iced::advanced::renderer::Settings::default(),
            std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
        ),
    )
    .expect("headless renderer");
    let mut ui = UserInterface::build(
        window,
        Size::new(400.0, 300.0),
        Cache::default(),
        &mut renderer,
    );
    let mut collector = SemanticsCollector::new();
    ui.operate(&renderer, &mut collector as &mut dyn Operation);

    let advertised = derive_context_menu_id(&row);
    let labels: Vec<_> = collector
        .collected()
        .iter()
        .filter(|node| node.id.as_ref() == Some(&advertised))
        .map(|node| node.semantics.label.clone())
        .collect();
    assert_eq!(labels, [Some("Row".into())]);
}
