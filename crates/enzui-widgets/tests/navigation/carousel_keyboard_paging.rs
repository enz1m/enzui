//! Arrow-key paging keeps the carousel's keyboard focus across page changes.
//!
//! A page whose own surface is focusable (a banner that opens its item) is
//! where Tab lands. The first arrow pages; the second must page again rather
//! than fall on a carousel that no longer owns focus. Focus stays on the
//! control that held it, and on the indicator it follows the selection.

use enzui_core::identity::derive_id;
use enzui_core::paging::PageId;
use enzui_widgets::carousel::{CarouselPage, Indicator, enz_carousel};
use enzui_widgets::list_row_surface::enz_list_row_surface;
use iced::advanced::widget::{Id, operation};
use iced::keyboard::key::Named;
use iced::widget::text;
use iced::{Element, Length};
use iced_test::Simulator;

const PAGES: [&str; 4] = ["text", "files", "photos", "music"];

#[derive(Debug, Clone, PartialEq)]
enum Msg {
    Selected(PageId),
    Open(&'static str),
}

fn surface_id(page: &str) -> Id {
    Id::from(format!("banner-{page}"))
}

const DOTS: &str = "banner-dots";

fn view(selected: &PageId) -> Element<'static, Msg> {
    view_with(selected, Indicator::Lines)
}

fn view_with(selected: &PageId, indicator: Indicator) -> Element<'static, Msg> {
    let pages = PAGES
        .iter()
        .map(|&page| {
            CarouselPage::new(page, move || {
                enz_list_row_surface(text(page), Msg::Open(page))
                    .id(surface_id(page))
                    .into()
            })
        })
        .collect();
    enz_carousel(pages, Some(selected.clone()), Msg::Selected)
        .id_prefix(DOTS)
        .indicator(indicator)
        .width(Length::Fixed(480.0))
        .height(Length::Fixed(240.0))
        .into()
}

struct FindFocused(Option<Id>);

impl operation::Operation for FindFocused {
    fn focusable(
        &mut self,
        id: Option<&Id>,
        _bounds: iced::Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        if state.is_focused() {
            self.0 = id.cloned();
        }
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn operation::Operation)) {
        operate(self);
    }
}

fn focused(ui: &mut Simulator<'_, Msg>) -> Option<Id> {
    let mut find = FindFocused(None);
    ui.operate(&mut find);
    find.0
}

fn selections(ui: &mut Simulator<'_, Msg>) -> Vec<PageId> {
    ui.drain()
        .filter_map(|message| match message {
            Msg::Selected(page) => Some(page),
            Msg::Open(_) => None,
        })
        .collect()
}

#[test]
fn repeated_arrows_keep_paging_from_a_focused_page_surface() {
    let mut selected = PageId::from(PAGES[0]);
    let mut ui = Simulator::new(view(&selected));
    ui.operate(&mut operation::focusable::focus::<()>(surface_id(PAGES[0])));

    for expected in &PAGES[1..] {
        let _ = ui.tap_key(Named::ArrowRight);
        let paged = selections(&mut ui);
        assert_eq!(
            paged,
            vec![PageId::from(*expected)],
            "each arrow press must page once, including after a page change"
        );
        selected = paged[0].clone();
        ui = ui.rebuild(view(&selected));
    }

    // The new page's surface holds focus, as the old one's did.
    assert_eq!(focused(&mut ui), Some(surface_id(PAGES[3])));

    let _ = ui.tap_key(Named::ArrowLeft);
    assert_eq!(selections(&mut ui), vec![PageId::from(PAGES[2])]);
}

#[test]
fn focus_on_the_indicator_follows_the_selection() {
    let mut selected = PageId::from(PAGES[0]);
    let mut ui = Simulator::new(view(&selected));
    ui.operate(&mut operation::focusable::focus::<()>(derive_id(
        DOTS, PAGES[0],
    )));

    for expected in &PAGES[1..] {
        let _ = ui.tap_key(Named::ArrowRight);
        let paged = selections(&mut ui);
        assert_eq!(paged, vec![PageId::from(*expected)]);
        selected = paged[0].clone();
        ui = ui.rebuild(view(&selected));
        // The selected indicator's accessible name is "Page X of N".
        assert_eq!(focused(&mut ui), Some(derive_id(DOTS, expected)));
    }
}

#[test]
fn repeated_arrows_keep_paging_without_indicators() {
    let mut selected = PageId::from(PAGES[0]);
    let mut ui = Simulator::new(view_with(&selected, Indicator::None));
    ui.operate(&mut operation::focusable::focus::<()>(surface_id(PAGES[0])));

    for expected in &PAGES[1..3] {
        let _ = ui.tap_key(Named::ArrowRight);
        let paged = selections(&mut ui);
        assert_eq!(paged, vec![PageId::from(*expected)]);
        selected = paged[0].clone();
        ui = ui.rebuild(view_with(&selected, Indicator::None));
    }

    assert_eq!(focused(&mut ui), Some(surface_id(PAGES[2])));
}
