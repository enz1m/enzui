//! Phone presentation.
//!
//! Desktop enzUI apps keep their sections in a sidebar or a titlebar switcher and their actions in
//! titlebar buttons. On a phone those sit out of thumb reach and are small, so a phone layout
//! moves them:
//!
//! - top-level sections go to a [bottom navigation bar](enz_bottom_nav)
//! - sub-pages are full-screen pages with a [header that has a back button](enz_page_header); the
//!   system back gesture (delivered as Alt+Left, see [`is_back_key`]) does the same as that button
//! - every page starts with the same one-line title bar ([main screens](enz_root_header),
//!   [sub-pages](enz_page_header), or a [`crate::title_bar`])
//! - sibling pages (the bottom bar's sections, a chip bar's sub-sections) turn with a sideways
//!   finger swipe too ([`enz_swipe_pages`], [`enz_nav_pages`]; see [`crate::page_swipe`])
//!
//! Whether to use the phone layout is [`is_phone`] (the session says so: `ENZ_FORM_FACTOR=phone`,
//! set by the enzimOS phone shell) or [`is_compact`] (a narrow window anywhere). Apps choose their
//! layout from that; the same app on a desktop is unchanged.

use std::sync::OnceLock;

use iced::widget::{Space, button, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding};

use crate::enz_icon;
use crate::theme_lookup::palette;

/// Width below which a window gets the phone layout even on a desktop
pub const COMPACT_WIDTH: f32 = 600.0;
/// Room left under the bottom navigation bar for the system gesture handle
pub const GESTURE_INSET: f32 = 14.0;
/// A phone's title bar, the same on every screen: one line with the title right after the
/// leading button (or at the page's inset, on a main screen), at most two actions and a menu
/// for the rest. Its title size at 100% text ([`title_size`])
pub const APP_BAR_TITLE: f32 = 20.0;
/// The least height of a phone's title bar ([`bar_height`])
pub const APP_BAR_HEIGHT: f32 = 56.0;
/// Where the title starts without a leading button (the pages' own inset)
pub const APP_BAR_INSET: f32 = 16.0;
/// The inset before a leading button (its touch target reaches further than its glyph)
pub const APP_BAR_LEADING_INSET: f32 = 4.0;
/// Between a leading button ([`TOUCH`] wide) and the title, and the title and its actions
pub const APP_BAR_GAP: f32 = 8.0;
/// The inset after the last action
pub const APP_BAR_TRAILING_INSET: f32 = 8.0;
/// A phone's bar and header buttons' glyph, at least
pub const APP_BAR_GLYPH: f32 = 20.0;
/// Minimum touch target (Material / Apple HIG: 44–48)
pub const TOUCH: f32 = 48.0;
/// The smallest a dense surface's icon button gets on a phone (a row's close / action buttons)
pub const MIN_TAP: f32 = 40.0;

/// Width (logical px) from which a phone app's window gets its desktop layout after all: it is
/// shown on a desktop (the phone's desktop mode forwards its apps there), not on the phone's own
/// screen (~400 wide upright, ~800 in landscape)
pub const DESKTOP_WIDTH: f32 = 900.0;

/// A phone title bar's title size at the current text size
#[must_use]
pub fn title_size() -> f32 {
    enzui_theme::text_scale::ui_px(APP_BAR_TITLE)
}

/// A phone title bar's glyph size at the current text size
#[must_use]
pub fn bar_glyph() -> f32 {
    enzui_theme::text_scale::ui_px(crate::icon::DEFAULT_ICON_SIZE).max(APP_BAR_GLYPH)
}

/// The height of a phone's title bar: [`APP_BAR_HEIGHT`], more where larger text or controls
/// need it
#[must_use]
pub fn bar_height() -> f32 {
    let line = crate::enz_text::line_box_px(title_size()) + 16.0;
    let control = crate::toolbar_icon::TitlebarAffordanceTokens::DEFAULT.effective_control_size() + 8.0;
    APP_BAR_HEIGHT.max(line).max(control)
}

/// Use the phone layout: the session is a phone (`ENZ_FORM_FACTOR=phone`) and the window isn't a
/// wide one on a desktop. Moving between the two switches the layout live (see
/// [`note_window_size`]).
pub fn is_phone() -> bool {
    phone_session() && !on_desktop()
}

/// The session is a phone (`ENZ_FORM_FACTOR=phone`)
/// Running on the phone (enzUI Mobile OS), whatever the window: a phone session, or an app the phone
/// started for its desktop (no `ENZ_FORM_FACTOR`, but the phone's chroot with its Android bridge).
/// For facts about the device (Android's shared folders, the phone's storage), where [`is_phone`]
/// says how the window is used.
pub fn phone_os() -> bool {
    static OS: OnceLock<bool> = OnceLock::new();
    *OS.get_or_init(|| phone_session() || std::path::Path::new("/androidcache/android-bridge.sock").exists())
}

fn phone_session() -> bool {
    static PHONE: OnceLock<bool> = OnceLock::new();
    *PHONE.get_or_init(|| {
        std::env::var("ENZ_FORM_FACTOR").map(|v| v.eq_ignore_ascii_case("phone")).unwrap_or(false)
    })
}

/// The window is a wide landscape one (an app forwarded to a desktop)
fn on_desktop() -> bool {
    let packed = WINDOW_SIZE.load(std::sync::atomic::Ordering::Relaxed);
    let (w, h) = ((packed >> 32) as f32, (packed & 0xffff_ffff) as f32);
    w >= DESKTOP_WIDTH && w > h
}

static WINDOW_SIZE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The app window's size (logical px), as last resized; true if that changed [`is_phone`] (the
/// caller rebuilds the app's widgets then)
pub fn note_window_size(width: f32, height: f32) -> bool {
    let before = is_phone();
    let packed = ((width.max(0.0) as u64) << 32) | height.max(0.0) as u64;
    WINDOW_SIZE.store(packed, std::sync::atomic::Ordering::Relaxed);
    let flipped = is_phone() != before;
    if flipped {
        // the theme follows: the desktop's (desktop sizing, window buttons) while not on the phone
        enzui_core::theme_file::set_desktop_profile(!is_phone());
    }
    flipped
}

/// The app window's width (logical px) as last noted by [`note_window_size`], if any
pub fn window_width() -> Option<f32> {
    let packed = WINDOW_SIZE.load(std::sync::atomic::Ordering::Relaxed);
    let w = (packed >> 32) as f32;
    (w > 0.0).then_some(w)
}

/// The on-screen keyboard is up (the compositor shrank the window for it): a phone's bottom
/// navigation steps aside like Android's and iOS's.
///
/// Judged by the window's shape, which works on any screen size: a portrait phone's app window
/// is at least ~1.7× as tall as it is wide (16:9 and taller screens); with the enzimOS keyboard
/// up it is ~1.4× (measured on a 20:9 phone). The cut-off sits between: 1.6×.
pub fn keyboard_up() -> bool {
    let packed = WINDOW_SIZE.load(std::sync::atomic::Ordering::Relaxed);
    let (w, h) = ((packed >> 32) as f32, (packed & 0xffff_ffff) as f32);
    is_phone() && w > 0.0 && h > 0.0 && h < w * 1.6
}

/// Use the phone layout for a window this wide: on a phone, or narrow anywhere
pub fn is_compact(window_width: f32) -> bool {
    is_phone() || (window_width > 0.0 && window_width < COMPACT_WIDTH)
}

/// The system back (the phone's back gesture arrives as Alt+Left; also the Back media key)
pub fn is_back_key(key: &iced::keyboard::Key, modifiers: iced::keyboard::Modifiers) -> bool {
    use iced::keyboard::{Key, key::Named};
    match key {
        Key::Named(Named::ArrowLeft) => modifiers.alt(),
        Key::Named(Named::BrowserBack) | Key::Named(Named::GoBack) => true,
        _ => false,
    }
}

/// One destination of the bottom navigation bar
pub struct NavItem<Message> {
    /// Icon name (enzUI / lucide)
    pub icon: &'static str,
    /// Label under the icon
    pub label: String,
    /// This is the current section
    pub selected: bool,
    /// Message when tapped
    pub on_press: Message,
    /// A count shown on the icon (unread, updates, …)
    pub badge: Option<u32>,
}

impl<Message> NavItem<Message> {
    /// A destination
    pub fn new(icon: &'static str, label: impl Into<String>, selected: bool, on_press: Message) -> Self {
        Self { icon, label: label.into(), selected, on_press, badge: None }
    }
    /// Show a count on the icon (0 shows none)
    pub fn badge(mut self, n: u32) -> Self {
        self.badge = (n > 0).then_some(n);
        self
    }
}

/// The destinations before and after the selected one (for a swipe between them)
pub fn nav_neighbours<Message: Clone>(items: &[NavItem<Message>]) -> (Option<Message>, Option<Message>) {
    let Some(i) = items.iter().position(|it| it.selected) else {
        return (None, None);
    };
    let prev = i.checked_sub(1).map(|j| items[j].on_press.clone());
    let next = items.get(i + 1).map(|it| it.on_press.clone());
    (prev, next)
}

/// A page that turns to `prev` / `next` with a sideways finger swipe (right to left: next)
pub fn enz_swipe_pages<'a, Message: Clone + 'a>(
    page: impl Into<Element<'a, Message>>,
    prev: Option<Message>,
    next: Option<Message>,
) -> Element<'a, Message> {
    if prev.is_none() && next.is_none() {
        return page.into();
    }
    crate::page_swipe::page_swipe(page, move |forward| if forward { next.clone() } else { prev.clone() })
}

/// Like [`enz_swipe_pages`], for media viewers: follows the finger 1:1 sideways and
/// lets a downward pull dismiss the viewer.
pub fn enz_swipe_pages_dismiss<'a, Message: Clone + 'a>(
    page: impl Into<Element<'a, Message>>,
    prev: Option<Message>,
    next: Option<Message>,
    dismiss: Option<Message>,
) -> Element<'a, Message> {
    if prev.is_none() && next.is_none() && dismiss.is_none() {
        return page.into();
    }
    crate::page_swipe::page_swipe_with_dismiss(
        page,
        move |forward| if forward { next.clone() } else { prev.clone() },
        dismiss,
    )
}

/// A section's page with the bottom navigation bar (solid or floating, see [`enz_nav_frame`]),
/// swiping sideways to the neighbouring sections (Material's "swipe between tabs")
pub fn enz_nav_pages<'a, Message: Clone + 'a>(
    page: impl Into<Element<'a, Message>>,
    items: Vec<NavItem<Message>>,
) -> Element<'a, Message> {
    enz_nav_frame(page, items, None)
}

/// The chips before and after the selected one of an [`enz_chip_bar`]'s chips
pub fn chip_neighbours<Message: Clone>(chips: &[(String, bool, Message)]) -> (Option<Message>, Option<Message>) {
    let Some(i) = chips.iter().position(|c| c.1) else {
        return (None, None);
    };
    let prev = i.checked_sub(1).map(|j| chips[j].2.clone());
    let next = chips.get(i + 1).map(|c| c.2.clone());
    (prev, next)
}

fn semibold() -> Font {
    Font { weight: iced::font::Weight::Semibold, ..Font::DEFAULT }
}

/// Bottom navigation bar (Material 3 / iOS tab bar): icon in a pill when selected, label under it
pub fn enz_bottom_nav<'a, Message: Clone + 'a>(items: Vec<NavItem<Message>>) -> Element<'a, Message> {
    if keyboard_up() {
        return Space::new().height(Length::Fixed(0.0)).into();
    }
    let current = items.iter().position(|i| i.selected);
    let mut bar = row![].width(Length::Fill);
    for item in items {
        let selected = item.selected;
        let icon_el: Element<'a, Message> = {
            let glyph = container(
                enz_icon(item.icon)
                    .size(22.0)
                    .tint_resolved(move |theme| {
                        let p = palette(theme);
                        if selected { p.accent } else { p.text_muted }
                    })
                    .into_element(),
            )
                .center_x(Length::Fixed(60.0))
                .padding([5, 0])
                .style(move |theme: &iced::Theme| {
                    let p = palette(theme);
                    // (the selected pill is drawn under it by the bar, sliding: enz_nav_slide)
                    container::Style {
                        text_color: Some(if selected { p.accent } else { p.text_muted }),
                        ..Default::default()
                    }
                });
            match item.badge {
                None => glyph.into(),
                Some(n) => iced::widget::stack![
                    glyph,
                    container(
                        container(text(if n > 99 { "99+".to_owned() } else { n.to_string() }).size(10.0).font(semibold()))
                            .padding([1, 5])
                            .style(|theme: &iced::Theme| {
                                let p = palette(theme);
                                container::Style {
                                    background: Some(Background::Color(p.danger)),
                                    border: Border { radius: 8.0.into(), ..Default::default() },
                                    text_color: Some(Color::WHITE),
                                    ..Default::default()
                                }
                            })
                    )
                    .width(Length::Fixed(60.0))
                    .align_x(Alignment::End)
                    .padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 0.0 }),
                ]
                .into(),
            }
        };
        let label = text(item.label).size(12.0).font(if selected { semibold() } else { Font::DEFAULT }).style(move |theme: &iced::Theme| {
            let p = palette(theme);
            text::Style { color: Some(if selected { p.text } else { p.text_muted }) }
        });
        bar = bar.push(
            button(column![icon_el, label].spacing(3).align_x(Alignment::Center))
                .on_press(item.on_press)
                .padding([7, 0])
                .width(Length::Fill)
                .style(|_, _| button::Style { background: None, ..Default::default() }),
        );
    }
    // the selected section's pill: 60 × 32 around the icon, at the top of its button (under the
    // button's 7 px padding)
    let bar = crate::nav_slide::enz_nav_slide(
        "enz-bottom-nav",
        bar,
        current,
        |b| iced::Rectangle { x: b.center_x() - 30.0, y: b.y + 7.0, width: 60.0, height: 32.0 },
        16.0,
        |theme| Color { a: 0.18, ..palette(theme).accent },
    );
    container(bar)
        .padding(Padding { top: 2.0, right: 6.0, bottom: GESTURE_INSET, left: 6.0 })
        .width(Length::Fill)
        .style(|theme: &iced::Theme| {
            let p = palette(theme);
            container::Style {
                background: Some(Background::Color(p.surface_alt)),
                border: Border { color: p.border, width: 0.0, radius: 0.0.into() },
                ..Default::default()
            }
        })
        .into()
}

/// The floating bar's height, its side margin, and its gap above the gesture handle
const FLOAT_NAV_HEIGHT: f32 = 62.0;
const FLOAT_NAV_SIDE: f32 = 18.0;
const FLOAT_NAV_BOTTOM: f32 = GESTURE_INSET + 4.0;
/// The bar's blur and tint: a light blur (the material's 5.5 is costly on a mobile GPU while a
/// page scrolls under it) with a stronger tint keeps the labels legible
const FLOAT_NAV_BLUR: f32 = 2.5;
const FLOAT_NAV_TINT: f32 = 0.55;

/// The bottom bar floats (a glass pill over the page) rather than sitting under it: the theme's
/// `sizing.bottom_nav_floating` (Settings), on a phone
pub fn nav_floating() -> bool {
    is_phone() && enzui_theme::control_scale::floating_nav()
}

/// A floating bottom navigation bar (iOS 26's tab bar): a glass pill over the content, inset
/// from the screen's edges, the selected section a lighter pill inside it
pub fn enz_floating_nav<'a, Message: Clone + 'a>(items: Vec<NavItem<Message>>) -> Element<'a, Message> {
    if keyboard_up() {
        return Space::new().height(Length::Fixed(0.0)).into();
    }
    let current = items.iter().position(|i| i.selected);
    let mut bar = row![].width(Length::Fill).height(Length::Fill).spacing(2).align_y(Alignment::Center);
    for item in items {
        let selected = item.selected;
        let glyph = enz_icon(item.icon)
            .size(22.0)
            .tint_resolved(move |theme| {
                let p = palette(theme);
                if selected { p.accent } else { p.text }
            })
            .into_element();
        let glyph: Element<'a, Message> = match item.badge {
            None => glyph,
            Some(n) => iced::widget::stack![
                container(glyph).center_x(Length::Fixed(44.0)),
                container(
                    container(text(if n > 99 { "99+".to_owned() } else { n.to_string() }).size(10.0).font(semibold()))
                        .padding([1, 5])
                        .style(|theme: &iced::Theme| container::Style {
                            background: Some(Background::Color(palette(theme).danger)),
                            border: Border { radius: 8.0.into(), ..Default::default() },
                            text_color: Some(Color::WHITE),
                            ..Default::default()
                        })
                )
                .width(Length::Fixed(44.0))
                .align_x(Alignment::End),
            ]
            .into(),
        };
        let label = text(item.label).size(10.5).font(semibold()).style(move |theme: &iced::Theme| {
            let p = palette(theme);
            text::Style { color: Some(if selected { p.accent } else { p.text }) }
        });
        bar = bar.push(
            button(
                container(column![glyph, label].spacing(1).align_x(Alignment::Center))
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .on_press(item.on_press)
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |theme: &iced::Theme, status| {
                let p = palette(theme);
                // (the selected one's lighter pill is drawn under the buttons, sliding: enz_nav_slide)
                let wash = if matches!(status, button::Status::Pressed) && !selected {
                    Some(Color { a: 0.08, ..p.text })
                } else {
                    None
                };
                button::Style {
                    background: wash.map(Background::Color),
                    border: Border { radius: ((FLOAT_NAV_HEIGHT - 8.0) / 2.0).into(), ..Default::default() },
                    ..Default::default()
                }
            }),
        );
    }
    let bar = crate::nav_slide::enz_nav_slide("enz-floating-nav", bar, current, |b| b, (FLOAT_NAV_HEIGHT - 8.0) / 2.0, |theme| Color {
        a: 0.16,
        ..palette(theme).text
    });
    let pill = crate::glass::enz_glass(container(bar).padding(4).height(Length::Fixed(FLOAT_NAV_HEIGHT)).width(Length::Fill))
        // frosted glass (blurred and darkened, a glass rim): the labels stay legible over any page
        .style(enzui_theme::MaterialStyle::FlatFrosted)
        .material_tokens(enzui_theme::MaterialTokens {
            blur_sigma: FLOAT_NAV_BLUR,
            tint_opacity: FLOAT_NAV_TINT,
            ..enzui_theme::MaterialStyle::FlatFrosted.builtin_tokens()
        })
        .radius(FLOAT_NAV_HEIGHT / 2.0)
        .elevation(2)
        .into_element();
    container(pill)
        .padding(Padding { top: 0.0, right: FLOAT_NAV_SIDE, bottom: FLOAT_NAV_BOTTOM, left: FLOAT_NAV_SIDE })
        .width(Length::Fill)
        .into()
}

/// A section's page with the bottom navigation and, optionally, what sits just above the bar (a
/// mini player, a progress strip). The bar is the solid [`enz_bottom_nav`] under the page, or —
/// when the theme says so ([`nav_floating`]) — the [floating glass pill](enz_floating_nav) over
/// it: the page then scrolls under the bar, and its scroll containers end with room for the bar
/// and `above` ([`crate::bottom_clearance`]), so nothing is left unreachable behind them. The
/// sections swipe sideways either way.
pub fn enz_nav_frame<'a, Message: Clone + 'a>(
    page: impl Into<Element<'a, Message>>,
    items: Vec<NavItem<Message>>,
    above: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let (prev, next) = nav_neighbours(&items);
    let page = enz_swipe_pages(page, prev, next);
    if !nav_floating() {
        let mut col = column![container(page).width(Length::Fill).height(Length::Fill)]
            .width(Length::Fill)
            .height(Length::Fill);
        if let Some(above) = above {
            col = col.push(above);
        }
        return col.push(enz_bottom_nav(items)).into();
    }
    // the bar's own height to start with: the page lays out before the bar is measured (the stack
    // lays out in order), and a retained layout may not run again before the page is scrolled
    let height = crate::bottom_clearance::slot();
    height.set((FLOAT_NAV_HEIGHT + FLOAT_NAV_BOTTOM).max(crate::bottom_clearance::last_measured()));
    let mut floating = column![].width(Length::Fill);
    if let Some(above) = above {
        floating = floating.push(above);
    }
    let floating = floating.push(enz_floating_nav(items));
    iced::widget::stack![
        container(crate::bottom_clearance::offer(page, height.clone()))
            .width(Length::Fill)
            .height(Length::Fill),
        container(crate::bottom_clearance::measure(floating, height))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_bottom(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// [`enz_nav_frame`] for a page with its own bottom chrome (a player bar floating over its foot,
/// with its own inset): when the bar floats, the page ends just above the pill instead of running
/// under it, so its chrome sits on the pill and nothing of it is covered
pub fn enz_nav_frame_above_bar<'a, Message: Clone + 'a>(
    page: impl Into<Element<'a, Message>>,
    items: Vec<NavItem<Message>>,
) -> Element<'a, Message> {
    if !nav_floating() || keyboard_up() {
        return enz_nav_frame(page, items, None);
    }
    let (prev, next) = nav_neighbours(&items);
    let page = enz_swipe_pages(page, prev, next);
    iced::widget::stack![
        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding { bottom: FLOAT_NAV_HEIGHT + FLOAT_NAV_BOTTOM + 6.0, ..Padding::ZERO }),
        container(enz_floating_nav(items)).width(Length::Fill).height(Length::Fill).align_bottom(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// A round header button (back, close, an action): [`TOUCH`] target, a wash when pressed
pub fn enz_header_button<'a, Message: Clone + 'a>(icon: &'static str, on_press: Message) -> Element<'a, Message> {
    button(container(enz_icon(icon).size(bar_glyph()).tint_resolved(|theme| palette(theme).text).into_element()).center_x(Length::Fixed(TOUCH)).center_y(Length::Fixed(TOUCH)))
        .on_press(on_press)
        .padding(0)
        .style(|theme: &iced::Theme, status| {
            let p = palette(theme);
            button::Style {
                background: matches!(status, button::Status::Pressed).then(|| Background::Color(p.surface_selected)),
                border: Border { radius: (TOUCH / 2.0).into(), ..Default::default() },
                text_color: p.text,
                ..Default::default()
            }
        })
        .into()
}

/// A page's header, laid out as [`crate::title_bar`]'s phone bar is
fn header_row<'a, Message: Clone + 'a>(
    title: String,
    leading: Option<Element<'a, Message>>,
    trailing: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut r = row![].align_y(Alignment::Center).height(Length::Fixed(bar_height()));
    let left = if leading.is_some() { APP_BAR_LEADING_INSET } else { APP_BAR_INSET };
    if let Some(leading) = leading {
        r = r.push(leading).push(Space::new().width(Length::Fixed(APP_BAR_GAP)));
    }
    r = r.push(
        container(
            crate::enz_text::enz_text(title)
                .size_px(title_size())
                .weight_rung(enzui_theme::WeightRung::Semibold)
                .single_line_elided()
                .full_width()
                .into_element(),
        )
        .width(Length::Fill),
    );
    if !trailing.is_empty() {
        r = r.push(Space::new().width(Length::Fixed(APP_BAR_GAP)));
    }
    for t in trailing {
        r = r.push(t);
    }
    container(r)
        .padding(Padding { top: 0.0, right: APP_BAR_TRAILING_INSET, bottom: 0.0, left })
        .width(Length::Fill)
        .into()
}

/// A sub-page's header: back button, title, trailing actions
pub fn enz_page_header<'a, Message: Clone + 'a>(
    title: impl Into<String>,
    on_back: Option<Message>,
    trailing: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    header_row(title.into(), on_back.map(|m| enz_header_button("arrow-left", m)), trailing)
}

/// A main screen's header: its title (with optional trailing actions), no leading button
pub fn enz_root_header<'a, Message: Clone + 'a>(title: impl Into<String>, trailing: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    header_row(title.into(), None, trailing)
}

/// Horizontal chips to pick a sub-section (what a desktop sidebar listed), scrolls sideways
pub fn enz_chip_bar<'a, Message: Clone + 'a>(chips: Vec<(String, bool, Message)>) -> Element<'a, Message> {
    chip_scroller(chips, Padding { top: 4.0, right: 16.0, bottom: 8.0, left: 16.0 }, Some(CHIP_BAR_ID))
}

/// One row of filter chips inside a page's padded content (a genre, a country, a tag: what a
/// desktop layout wraps over several lines of buttons), scrolling sideways. Material's filter
/// chips: a page keeps one line for them, however many there are.
pub fn enz_chip_row<'a, Message: Clone + 'a>(chips: Vec<(String, bool, Message)>) -> Element<'a, Message> {
    chip_scroller(chips, Padding { top: 2.0, right: 0.0, bottom: 2.0, left: 0.0 }, None)
}

fn chip_scroller<'a, Message: Clone + 'a>(
    chips: Vec<(String, bool, Message)>,
    padding: Padding,
    id: Option<&'static str>,
) -> Element<'a, Message> {
    let mut r = row![].spacing(8).padding(padding);
    for (label, on, msg) in chips {
        r = r.push(
            button(container(text(label).size(14.0).font(if on { semibold() } else { Font::DEFAULT })).padding([8, 16]))
                .on_press(msg)
                .padding(0)
                .style(move |theme: &iced::Theme, status| {
                    let p = palette(theme);
                    let pressed = matches!(status, button::Status::Pressed);
                    button::Style {
                        background: Some(Background::Color(if on {
                            Color { a: 0.20, ..p.accent }
                        } else if pressed {
                            p.surface_selected
                        } else {
                            p.surface_hover
                        })),
                        border: Border { radius: 18.0.into(), ..Default::default() },
                        text_color: if on { p.accent } else { p.text },
                        ..Default::default()
                    }
                }),
        );
    }
    let mut scroller = iced::widget::scrollable(r)
        .direction(iced::widget::scrollable::Direction::Horizontal(
            iced::widget::scrollable::Scrollbar::new().width(0).scroller_width(0),
        ))
        .width(Length::Fill);
    if let Some(id) = id {
        scroller = scroller.id(id);
    }
    crate::page_swipe::swipe_exempt(scroller)
}

/// The [`enz_chip_bar`]'s scrollable (one chip bar per page)
pub const CHIP_BAR_ID: &str = "enz-chip-bar";

/// Scroll the [`enz_chip_bar`] so chip `index` of `labels` is in view (return it from the update
/// that selected the chip). The chip's position is estimated from the labels; the bar clamps the
/// rest, so the last chips simply scroll the bar to its end.
pub fn reveal_chip<T>(labels: &[&str], index: usize) -> iced::Task<T> {
    // chip = label (≈ 7.6 px a character at 14 px) + 32 padding, 8 apart, after a 16 inset
    let before: f32 = labels
        .iter()
        .take(index)
        .map(|l| l.chars().count() as f32 * 7.6 + 32.0 + 8.0)
        .sum();
    let x = (before - 16.0).max(0.0);
    iced::widget::operation::scroll_to(
        CHIP_BAR_ID,
        iced::widget::operation::AbsoluteOffset { x: Some(x), y: None },
        iced::widget::operation::Animation::Instant,
    )
}

/// The phone page frame: header on top, content filling, bottom navigation under it
pub fn enz_phone_frame<'a, Message: Clone + 'a>(
    header: Option<Element<'a, Message>>,
    content: Element<'a, Message>,
    bottom: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let header_shown = header.is_some();
    let mut col = column![].width(Length::Fill).height(Length::Fill);
    if let Some(h) = header {
        col = col.push(h);
    }
    // the header rests on the page; a line marks it once the content is scrolled under it
    let edge = crate::scroll_edge::enz_scroll_edge(container(content).width(Length::Fill).height(Length::Fill), 0.0, header_shown);
    col = col.push(edge);
    if let Some(b) = bottom {
        col = col.push(b);
    }
    container(col)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|theme: &iced::Theme| container::Style {
            background: Some(Background::Color(palette(theme).background)),
            ..Default::default()
        })
        .into()
}
