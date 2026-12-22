//! Choose one of the installed apps to open something with.
//!
//! [`enz_app_chooser`] is a search field above one list: the apps that open
//! this kind of file first, then, as soon as there is something to search for,
//! every other installed app under a heading that says it may not work. It is
//! the content of an Open With dialog; the title, the buttons and choices such
//! as "Always use this app" belong to the caller.
//!
//! The search field takes the keyboard when the chooser appears and keeps it:
//! typing searches, the arrow keys and Page Up and Page Down move through the
//! list, Enter opens. A click selects, a double click opens.
//!
//! Keep an [`AppChooserState`] and hand it every event. It answers with the ID
//! of the app to open when the event asks for that.

use crate::enz_text::{TextSize, TextTone, enz_text};
use crate::icon::IconSource;
use crate::list_row_surface::enz_list_row_surface;
use crate::scroll_view::ScrollTranslation;
use crate::surface_stack::SpaceToken;
use crate::virtual_list::enz_virtual_list;
use enzui_core::localization;
use enzui_core::virtual_sequence::{ItemProvider, KeyedProvider, SequenceKey};
use enzui_theme::text_scale::ui_px;
use iced::advanced::widget::Id;
use iced::font::Weight;
use iced::keyboard::key::Named;
use iced::widget::{Space, column, container, row};
use iced::{Alignment, Element, Length, Padding, Task};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

const ROW_HEIGHT: f32 = 44.0;
const ROW_GAP: f32 = 2.0;
const ICON_SIZE: f32 = 28.0;
const CONTENT_INSET: f32 = 10.0;
/// Most rows the list shows without scrolling.
const MAX_ROWS: usize = 8;
/// Rows the list always has room for, so that a search has somewhere to go.
const MIN_ROWS: usize = 5;
/// Keeps the notes at the end of the rows clear of the scrollbar.
const SCROLLBAR_ROOM: f32 = 12.0;
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// An installed app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppChoice {
    /// Desktop-file ID, which a search also looks at.
    pub id: String,
    /// The name shown.
    pub name: String,
    /// Its icon, an SVG or a raster image.
    pub icon: Option<PathBuf>,
    /// Whether the app says it opens this kind of file.
    pub opens: bool,
    /// A few quiet words at the end of the row, such as "Default".
    pub note: Option<String>,
}

/// What happened in the chooser. Hand it to [`AppChooserState::update`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppChooserEvent {
    /// The search changed.
    Search(String),
    /// The selection moves by this many apps.
    Move(isize),
    /// An app was clicked.
    Click(String),
    /// The selected app should open.
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Opens,
    Others,
    App(usize),
}

/// The apps on offer, the search and the selection.
#[derive(Clone, Debug)]
pub struct AppChooserState {
    kind: String,
    apps: Vec<AppChoice>,
    query: String,
    rows: Vec<Row>,
    selected: Option<usize>,
    clicked: Option<(usize, Instant)>,
    scroll: ScrollTranslation,
    // The height the list was last built with.
    height: Rc<Cell<f32>>,
}

impl AppChooserState {
    /// Offers `apps`, in this order, for files called `kind`, such as "JPEG
    /// pictures". The first app is selected. Without an app that opens them,
    /// all apps are listed and none is selected.
    #[must_use]
    pub fn new(kind: impl Into<String>, apps: Vec<AppChoice>) -> Self {
        let mut state = Self {
            kind: kind.into(),
            apps,
            query: String::new(),
            rows: Vec::new(),
            selected: None,
            clicked: None,
            scroll: ScrollTranslation::new(),
            height: Rc::new(Cell::new(0.0)),
        };
        state.list();
        state
    }

    /// The name of the files, such as "JPEG pictures".
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// Every app on offer.
    #[must_use]
    pub fn apps(&self) -> &[AppChoice] {
        &self.apps
    }

    /// The app that would open now.
    #[must_use]
    pub fn selected(&self) -> Option<&AppChoice> {
        self.apps.get(self.selected?)
    }

    /// Selects the app with this ID, if it is in the list.
    pub fn select(&mut self, id: &str) {
        let found = self.shown().find(|index| self.apps[*index].id == id);
        self.selected = found.or(self.selected);
    }

    /// Replaces the apps, keeping the search and, where possible, the
    /// selection.
    pub fn replace(&mut self, apps: Vec<AppChoice>) {
        let selected = self.selected().map(|app| app.id.clone());
        self.apps = apps;
        self.clicked = None;
        self.list();
        if let Some(id) = selected {
            self.select(&id);
        }
    }

    /// Applies `event`. Returns the ID of the app to open, if the event asks
    /// for it, and a task that keeps the selection in view. `id` is the one
    /// given to [`enz_app_chooser`].
    #[must_use = "the task scrolls the list"]
    pub fn update<Message: Send + 'static>(
        &mut self,
        event: AppChooserEvent,
        id: &'static str,
    ) -> (Option<String>, Task<Message>) {
        let mut open = false;
        match event {
            AppChooserEvent::Search(query) => {
                self.query = query;
                self.clicked = None;
                self.list();
                return (None, scroll_to(id, 0.0));
            }
            AppChooserEvent::Move(by) => {
                self.clicked = None;
                let shown: Vec<usize> = self.shown().collect();
                let at = shown.iter().position(|index| Some(*index) == self.selected);
                let to = at.map_or(0, |at| at.saturating_add_signed(by));
                self.selected = shown.get(to).or_else(|| shown.last()).copied();
            }
            AppChooserEvent::Click(app) => {
                self.select(&app);
                let now = Instant::now();
                open = self
                    .clicked
                    .zip(self.selected)
                    .is_some_and(|(last, now_on)| {
                        last.0 == now_on && now.duration_since(last.1) <= DOUBLE_CLICK
                    });
                self.clicked = self.selected.map(|index| (index, now));
            }
            AppChooserEvent::Open => open = true,
        }
        let app = self.selected().filter(|_| open).map(|app| app.id.clone());
        (app, self.reveal(id))
    }

    fn shown(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().filter_map(|row| match row {
            Row::App(index) => Some(*index),
            _ => None,
        })
    }

    // Lists the apps that match and selects the first.
    fn list(&mut self) {
        let query = self.query.trim().to_lowercase();
        // An app whose name starts with the search comes before one that only
        // contains it, and one found by its ID comes last.
        let rank = |app: &AppChoice| {
            let name = app.name.to_lowercase();
            if name.starts_with(&query) {
                Some(0)
            } else if name.split_whitespace().any(|word| word.starts_with(&query)) {
                Some(1)
            } else if name.contains(&query) {
                Some(2)
            } else {
                app.id.to_lowercase().contains(&query).then_some(3)
            }
        };
        let matching = |opens: bool| {
            let mut found: Vec<(usize, usize)> = (self.apps.iter().enumerate())
                .filter(|(_, app)| app.opens == opens)
                .filter_map(|(index, app)| Some((rank(app)?, index)))
                .collect();
            found.sort_by_key(|(rank, _)| *rank);
            found.into_iter().map(|(_, index)| Row::App(index))
        };
        let none_opens = !self.apps.iter().any(|app| app.opens);
        let mut rows: Vec<Row> = matching(true).collect();
        if !query.is_empty() && !rows.is_empty() {
            rows.insert(0, Row::Opens);
        }
        if !query.is_empty() || none_opens {
            let mut others = matching(false).peekable();
            if others.peek().is_some() {
                rows.push(Row::Others);
                rows.extend(others);
            }
        }
        self.rows = rows;
        let first = self.shown().next();
        self.selected = first.filter(|_| !none_opens || !query.is_empty());
    }

    fn reveal<Message: Send + 'static>(&self, id: &'static str) -> Task<Message> {
        let Some(mut row) = (self.rows.iter())
            .position(|row| matches!((row, self.selected), (Row::App(a), Some(b)) if *a == b))
        else {
            return Task::none();
        };
        let height = row_height();
        let seen = self.scroll.get().y;
        let end = (row + 1) as f32 * height;
        // The heading above the first app of a section comes with it.
        if row > 0 && !matches!(self.rows[row - 1], Row::App(_)) {
            row -= 1;
        }
        let view = self.height.get();
        let top = row as f32 * height;
        if top < seen {
            scroll_to(id, top)
        } else if end > seen + view {
            scroll_to(id, end - view)
        } else {
            Task::none()
        }
    }
}

/// Names files of the type `mime` in the plural, in words that fit "Opens …"
/// and "Always use this app for …": "JPEG pictures", "PDF files". `name` is one
/// such file; its ending names a type that has no better name. A link has the
/// type `x-scheme-handler/…`: "web links".
#[must_use]
pub fn file_kind(mime: &str, name: &str) -> String {
    match mime.strip_prefix("x-scheme-handler/") {
        Some("http" | "https") => return localization::text("enzui-file-kind-web-links"),
        Some(scheme) => return with("enzui-file-kind-links", "type", scheme),
        None => {}
    }
    let ending = Path::new(name)
        .extension()
        .and_then(|ending| ending.to_str())
        .filter(|ending| ending.len() <= 12)
        .map(str::to_lowercase);
    let subtype = mime.split_once('/').map_or("", |(_, subtype)| subtype);
    let short = match (subtype, ending) {
        ("jpeg", _) => "JPEG".to_owned(),
        ("tiff", _) => "TIFF".to_owned(),
        ("plain", _) => return localization::text("enzui-file-kind-text"),
        (_, Some(ending)) if ending.len() <= 4 => ending.to_uppercase(),
        (_, Some(ending)) => format!(".{ending}"),
        (_, None) => return localization::text("enzui-file-kind-unknown"),
    };
    let key = match mime.split_once('/') {
        Some(("image", _)) => "enzui-file-kind-pictures",
        Some(("video", _)) => "enzui-file-kind-videos",
        Some(("audio", _)) => "enzui-file-kind-audio",
        _ => "enzui-file-kind-files",
    };
    with(key, "type", &short)
}

fn row_height() -> f32 {
    ui_px(ROW_HEIGHT) + ROW_GAP
}

fn list_id(id: &str) -> Id {
    Id::from(format!("{id}-apps"))
}

fn row_id(id: &str, app: &str) -> Id {
    enzui_core::identity::derive_id(id, app)
}

fn scroll_to<Message: Send + 'static>(id: &str, y: f32) -> Task<Message> {
    iced::widget::operation::scroll_to(
        list_id(id),
        iced::widget::scrollable::AbsoluteOffset { x: 0.0, y },
        iced::advanced::widget::operation::Animation::Instant,
    )
}

struct Rows(Vec<(Row, String)>);

impl ItemProvider<Row> for Rows {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
    fn item(&self, index: u64) -> Option<Row> {
        Some(self.0.get(usize::try_from(index).ok()?)?.0)
    }
}

impl KeyedProvider<Row> for Rows {
    fn key(&self, index: u64) -> Option<SequenceKey> {
        Some(SequenceKey::new(
            self.0.get(usize::try_from(index).ok()?)?.1.as_str(),
        ))
    }
}

/// Builder for the search field and the list. See the module docs.
#[must_use]
pub struct EnzAppChooser<'a, Message> {
    id: &'static str,
    state: &'a AppChooserState,
    on_event: Rc<dyn Fn(AppChooserEvent) -> Message + 'a>,
    loading: bool,
    takes_focus: bool,
    max_height: f32,
    missing: Option<enzui_core::Action<Message>>,
}

/// Creates the chooser. `id` also names the search field, so it can be focused.
pub fn enz_app_chooser<'a, Message: Clone + 'a>(
    id: &'static str,
    state: &'a AppChooserState,
    on_event: impl Fn(AppChooserEvent) -> Message + 'a,
) -> EnzAppChooser<'a, Message> {
    EnzAppChooser {
        id,
        state,
        on_event: Rc::new(on_event),
        loading: false,
        takes_focus: true,
        max_height: f32::INFINITY,
        missing: None,
    }
}

impl<'a, Message: Clone + 'a> EnzAppChooser<'a, Message> {
    /// Shows that the apps are still being looked up.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Whether the search field takes the keyboard when it appears, which is
    /// the default.
    pub fn takes_focus(mut self, takes_focus: bool) -> Self {
        self.takes_focus = takes_focus;
        self
    }

    /// Limits the height of the list, in pixels, for a low window. The list
    /// only takes heights that end with a whole row.
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = height;
        self
    }

    /// Offers a way on when no installed app matches the search, such as
    /// looking in the Store.
    pub fn missing_action(mut self, action: enzui_core::Action<Message>) -> Self {
        self.missing = Some(action);
        self
    }

    /// Builds the search field and the list.
    #[must_use]
    pub fn into_element(self) -> Element<'a, Message> {
        let state = self.state;
        // Searching never changes the height, so the dialog stays still.
        let openers = state.apps.iter().filter(|app| app.opens).count();
        let wanted = if openers == 0 { MAX_ROWS } else { openers };
        let fitting = (self.max_height / row_height()) as usize;
        let rows = wanted.clamp(MIN_ROWS, MAX_ROWS).min(fitting.max(2));
        let height = rows as f32 * row_height();
        state.height.set(height);

        let list = if state.rows.is_empty() {
            let page = self.empty();
            container(page)
                .center_x(Length::Fill)
                .center_y(height)
                .into()
        } else {
            self.list(height)
        };
        let on_search = Rc::clone(&self.on_event);
        let search = crate::search_field::enz_search_field(&state.query, move |query| {
            on_search(AppChooserEvent::Search(query))
        })
        .placeholder(localization::text("enzui-app-chooser-search"))
        .id(self.id)
        .active_descendant(state.selected().map(|app| row_id(self.id, &app.id)))
        .focus_on_mount(self.takes_focus)
        .on_clear((self.on_event)(AppChooserEvent::Search(String::new())))
        .on_submit((self.on_event)(AppChooserEvent::Open))
        .width(Length::Fill)
        .into_element();
        let on_key = self.on_event;
        let page = rows.saturating_sub(1).max(1) as isize;
        crate::keyboard_capture::keyboard_capture_any_focus(
            column![search, list].spacing(SpaceToken::Sm.px()),
            move |key, modifiers| {
                if modifiers.command() || modifiers.alt() || modifiers.logo() {
                    return None;
                }
                let iced::keyboard::Key::Named(key) = key else {
                    return None;
                };
                let by = match key {
                    Named::ArrowDown => 1,
                    Named::ArrowUp => -1,
                    Named::PageDown => page,
                    Named::PageUp => -page,
                    _ => return None,
                };
                Some(on_key(AppChooserEvent::Move(by)))
            },
        )
    }

    fn empty(&self) -> Element<'a, Message> {
        if self.loading {
            return row![
                crate::spinner::enz_spinner().size(16.0).into_element(),
                enz_text(localization::text("enzui-app-chooser-loading"))
                    .tone(TextTone::Muted)
                    .into_element(),
            ]
            .spacing(SpaceToken::Sm.px())
            .align_y(Alignment::Center)
            .into();
        }
        let query = self.state.query.trim();
        if query.is_empty() {
            return enz_text(localization::text("enzui-app-chooser-none"))
                .tone(TextTone::Muted)
                .into_element();
        }
        let mut page =
            crate::status_page::enz_status_page(with("enzui-app-chooser-missing", "name", query))
                .description(localization::text("enzui-app-chooser-missing-detail"))
                .icon("search-x")
                .compact(true);
        if let Some(action) = &self.missing {
            page = page
                .primary_action(action.clone())
                .primary_action_emphasis(crate::action_emphasis::ActionEmphasis::Neutral);
        }
        page.into_element()
    }

    fn list(&self, height: f32) -> Element<'a, Message> {
        let state = self.state;
        let rows = state.rows.iter().map(|row| {
            let key = match row {
                Row::Opens => ":opens".to_owned(),
                Row::Others => ":others".to_owned(),
                Row::App(index) => state.apps[*index].id.clone(),
            };
            (*row, key)
        });
        let total = state.shown().count();
        let scrolls = state.rows.len() as f32 * row_height() > height;
        let room = if scrolls { SCROLLBAR_ROOM } else { 0.0 };
        let (id, on_event) = (self.id, Rc::clone(&self.on_event));
        let list = enz_virtual_list(
            Rc::new(Rows(rows.collect())),
            row_height(),
            move |at, row| {
                let content = match row {
                    Row::Opens => {
                        heading(with("enzui-app-chooser-opens", "kind", &state.kind), None)
                    }
                    Row::Others => heading(
                        localization::text("enzui-app-chooser-others"),
                        Some(with("enzui-app-chooser-may-not-open", "kind", &state.kind)),
                    ),
                    Row::App(index) => {
                        let app = &state.apps[*index];
                        let position = (state.rows.iter().take(at as usize + 1))
                            .filter(|row| matches!(row, Row::App(_)))
                            .count();
                        let on = state.selected == Some(*index);
                        app_row(app, on, on_event(AppChooserEvent::Click(app.id.clone())))
                            .id(row_id(id, &app.id))
                            .semantics(crate::listbox_shape::listbox_option(
                                app.name.clone(),
                                on,
                                position,
                                total,
                            ))
                            .into_element()
                    }
                };
                container(content).padding(Padding::ZERO.right(room)).into()
            },
        )
        .viewport_height(height)
        .self_scrolling(state.scroll.clone())
        .keyboard_scroll(false)
        .always_show_scrollbar(true)
        .id(list_id(self.id))
        .into_element();
        let name = localization::text("enzui-app-chooser-apps");
        crate::semantics_container::SemanticsContainer::new(
            list,
            crate::listbox_shape::listbox(name),
        )
        .into()
    }
}

fn with(key: &str, name: &str, value: &str) -> String {
    let mut arguments = localization::Arguments::new();
    arguments.set(name, value);
    localization::text_with(key, &arguments)
}

fn heading<'a, Message: 'a>(title: String, detail: Option<String>) -> Element<'a, Message> {
    let title = enz_text(title)
        .size(TextSize::Footnote)
        .weight(Weight::Semibold)
        .tone(TextTone::Muted)
        .into_element();
    let mut line = row![title]
        .spacing(SpaceToken::Sm.px())
        .align_y(Alignment::Center);
    if let Some(detail) = detail {
        line = line.push(Space::new().width(Length::Fill)).push(
            enz_text(detail)
                .size(TextSize::Footnote)
                .tone(TextTone::Muted)
                .lines(1)
                .into_element(),
        );
    }
    container(line)
        .padding([0.0, CONTENT_INSET])
        .width(Length::Fill)
        .center_y(ui_px(ROW_HEIGHT))
        .into()
}

fn app_row<'a, Message: Clone + 'a>(
    app: &AppChoice,
    selected: bool,
    on_click: Message,
) -> crate::list_row_surface::EnzListRowSurface<'a, Message> {
    let icon = (app.icon.as_deref()).map_or_else(|| "app-window".into(), IconSource::from_file);
    let name = enz_text(app.name.clone())
        .size(TextSize::Body)
        .lines(1)
        .full_width()
        .into_element();
    let mut line = row![icon.into_element(ICON_SIZE), name]
        .spacing(SpaceToken::Md.px())
        .align_y(Alignment::Center);
    if let Some(note) = &app.note {
        line = line.push(
            enz_text(note.clone())
                .size(TextSize::Callout)
                .tone(TextTone::Muted)
                .into_element(),
        );
    }
    // The search field keeps the keyboard, so rows are no Tab stops.
    enz_list_row_surface(line, on_click)
        .embedded(true)
        .selected(selected)
        .selectable(true)
        .label(app.name.clone())
        .row_height(ui_px(ROW_HEIGHT))
        .outer_gutter(0.0)
        .content_padding(CONTENT_INSET)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_finds_every_app_and_a_double_click_opens_one() {
        let app = |id: &str, name: &str, opens| AppChoice {
            id: id.to_owned(),
            name: name.to_owned(),
            icon: None,
            opens,
            note: None,
        };
        let mut state = AppChooserState::new(
            "JPEG pictures",
            vec![
                app("photos", "Photos", true),
                app("org.gimp.GIMP", "Image Manipulation Program", true),
                app("inkscape", "Inkscape", false),
                app("notes", "Sticky Ink", false),
            ],
        );
        let mut send = |event| state.update::<()>(event, "apps").0;
        assert_eq!(send(AppChooserEvent::Move(1)), None);
        assert_eq!(
            send(AppChooserEvent::Open).as_deref(),
            Some("org.gimp.GIMP")
        );
        // The others only show up in a search, best match first.
        assert_eq!(send(AppChooserEvent::Move(5)), None);
        assert_eq!(
            send(AppChooserEvent::Open).as_deref(),
            Some("org.gimp.GIMP")
        );
        let _ = send(AppChooserEvent::Search("ink".to_owned()));
        assert_eq!(send(AppChooserEvent::Open).as_deref(), Some("inkscape"));
        let _ = send(AppChooserEvent::Search("gimp".to_owned()));
        assert_eq!(
            send(AppChooserEvent::Open).as_deref(),
            Some("org.gimp.GIMP")
        );
        let _ = send(AppChooserEvent::Search("nothing".to_owned()));
        assert_eq!(send(AppChooserEvent::Open), None);
        let _ = send(AppChooserEvent::Search(String::new()));
        assert_eq!(send(AppChooserEvent::Click("photos".to_owned())), None);
        let again = send(AppChooserEvent::Click("photos".to_owned()));
        assert_eq!(again.as_deref(), Some("photos"));
    }
}
