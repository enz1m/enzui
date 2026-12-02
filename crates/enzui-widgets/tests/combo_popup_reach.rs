//! Where the runtime shows overlays in popup surfaces of their own, a list
//! widened to a very long option still fits the window: the option is cut
//! short instead of the list spilling past the window edge.
//!
//! This is its own test binary because the popup reach is process-wide.

use enzui_core::collect::{CollectedNode, SemanticsCollector};
use enzui_core::semantics::Role;
use enzui_widgets::combo_box::enz_combo_box;
use iced::advanced::widget::Operation;
use iced::{Element, Event, Point, Size, Theme};
use iced_test::runtime::user_interface::{Cache, UserInterface};

const WINDOW: Size = Size::new(400.0, 300.0);

struct Host {
    renderer: iced_test::renderer::Renderer,
    cache: Cache,
    options: Vec<String>,
}

impl Host {
    fn view(&self) -> Element<'static, String> {
        iced::widget::container(
            enz_combo_box(
                "Model",
                self.options.clone(),
                Some(self.options[0].clone()),
                |option| option,
            )
            .into_element(),
        )
        .width(160)
        .into()
    }

    fn ui(&mut self) -> UserInterface<'static, String, Theme, iced_test::renderer::Renderer> {
        UserInterface::build(
            self.view(),
            WINDOW,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        )
    }

    fn collect(&mut self) -> Vec<CollectedNode> {
        let mut ui = self.ui();
        let mut collector = SemanticsCollector::new();
        ui.operate(&self.renderer, &mut collector as &mut dyn Operation);
        self.cache = ui.into_cache();
        collector.into_collected()
    }

    fn click(&mut self, point: Point) {
        let button = iced::mouse::Button::Left;
        let mut ui = self.ui();
        let _ = ui.update(
            &iced::advanced::graphics::core::window::Headless,
            &iced::advanced::graphics::core::shell::Waker::noop(),
            &[
                Event::Mouse(iced::mouse::Event::ButtonPressed(button)),
                Event::Mouse(iced::mouse::Event::ButtonReleased(button)),
            ],
            iced::advanced::mouse::Cursor::Available(point),
            &mut self.renderer,
            &mut iced::advanced::shell::Bus::new(),
        );
        self.cache = ui.into_cache();
    }
}

#[test]
fn a_very_long_option_widens_the_list_only_to_the_window() {
    iced::advanced::overlay::set_popup_reach(Some(Size::new(2000.0, 2000.0)));
    let mut host = Host {
        renderer: iced_test::futures::futures::executor::block_on(
            <iced_test::renderer::Renderer as iced::advanced::renderer::Headless>::new(
                iced::advanced::renderer::Settings::default(),
                std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
            ),
        )
        .expect("headless renderer"),
        cache: Cache::default(),
        options: vec!["Automatic".into(), "A very long option ".repeat(12)],
    };
    let trigger = host
        .collect()
        .into_iter()
        .find(|n| n.semantics.role == Role::ComboBox)
        .expect("the field is published")
        .bounds;
    host.click(Point::new(
        trigger.x + trigger.width / 2.0,
        trigger.y + trigger.height / 2.0,
    ));
    let list = host
        .collect()
        .into_iter()
        .find(|n| n.semantics.role == Role::ListBox)
        .expect("a click opens the list")
        .bounds;
    assert!(
        list.width > trigger.width,
        "the list widens past its trigger: {list:?}"
    );
    assert!(
        list.x >= 0.0 && list.x + list.width <= WINDOW.width,
        "the list stays inside the window: {list:?}"
    );
}
