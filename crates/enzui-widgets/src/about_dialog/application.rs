use crate::{
    action_bar::ActionItem,
    capped_dialog_body::CappedDialogBody,
    link::{LinkTone, enz_link},
    modal_host::{
        ModalHostEvent, enz_modal_host, initial_focus_operation, presentation_scope_id,
        scoped_focus_operation,
    },
    modal_surface::enz_modal_surface,
    scroll_view::enz_scroll_view,
    settings_dialog::SettingsPage,
    text::{TextSize, TextTone, enz_text},
};
use enzui_core::{Action, action_overflow::Descriptor, localization::text, modal::DismissCause};
use iced::{
    Alignment::Center,
    Element, Length, Task,
    widget::{Space, column, container, row, svg},
};

const SCOPE: &str = "enzui-app-about";

/// Application identity shared by the Settings page and overflow dialog.
#[derive(Clone, Copy, Debug)]
pub struct AppAbout {
    /// Display name.
    pub name: &'static str,
    /// Full-colour application artwork.
    pub icon: &'static [u8],
    /// Short summary of the application's purpose.
    pub description: &'static str,
    /// Installed application version.
    pub version: &'static str,
    /// SPDX licence expression.
    pub license: &'static str,
    /// Public HTTPS source repository.
    pub repository: &'static str,
}

/// Messages from the overflow action and the hosted About surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AboutAction {
    /// Present About and focus its first control.
    Show,
    /// Keyboard navigation and dismissal.
    Modal(ModalHostEvent),
    /// A link activated by the user.
    Visit(AboutLink),
}

/// A destination supplied by the app's metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AboutLink(&'static str);

impl AboutLink {
    /// HTTPS destination for applications that handle navigation themselves.
    pub fn url(self) -> &'static str {
        self.0
    }

    /// Ask the desktop to open this HTTPS destination off the UI thread.
    pub fn open(self) {
        use enzui_core::portal::{
            CancelReason, PortalOutcome,
            open_uri::{OpenUri, OpenUriRequest, desktop_launcher::host_open_uri_backend},
            parent::PortalParent,
        };
        use std::time::{Duration, Instant};
        if !self.0.starts_with("https://") {
            return;
        }
        let Ok(uri) = OpenUri::parse(self.0) else {
            return;
        };
        let result = std::thread::Builder::new()
            .name("about-link".into())
            .spawn(move || {
                let mut backend = host_open_uri_backend();
                let Ok(mut pending) =
                    OpenUriRequest::new(uri, PortalParent::None).start(backend.as_mut(), |_| true)
                else {
                    log::warn!("Could not start About link request");
                    return;
                };
                let deadline = Instant::now() + Duration::from_secs(30);
                loop {
                    if let Some(reply) = pending.poll(backend.as_mut()) {
                        if !matches!(reply, PortalOutcome::Completed(())) {
                            log::warn!("About link did not open");
                        }
                        return;
                    }
                    if Instant::now() >= deadline {
                        let _ = pending.cancel(CancelReason::Application);
                        let _ = pending.settle(backend.as_mut());
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            });
        if let Err(error) = result {
            log::warn!("Could not launch About link worker: {error}");
        }
    }
}

impl AboutAction {
    /// Apply a dialog event to this window's open flag and run scoped focus traversal.
    pub fn update<M: Send + 'static>(self, open: &mut bool) -> Task<M> {
        let scope = presentation_scope_id(SCOPE);
        let operation = match self {
            Self::Show => {
                *open = true;
                Some(initial_focus_operation(scope))
            }
            Self::Modal(ModalHostEvent::Dismissed(_)) => {
                *open = false;
                None
            }
            Self::Modal(event) => scoped_focus_operation(event, scope),
            Self::Visit(link) => {
                link.open();
                None
            }
        };
        operation.map_or_else(Task::none, iced::advanced::widget::operate)
    }
}

/// Localized About page in Settings.
pub fn about_page() -> SettingsPage {
    SettingsPage::new("about", text("enzui-about-page"))
        .icon("info")
        .at_end(true)
}

impl AppAbout {
    /// A labelled command that always stays in the overflow menu.
    pub fn action<'a, M: Clone + 'a>(self, show: M) -> ActionItem<'a, M> {
        ActionItem::command(
            Descriptor::new(SCOPE).always_overflow(),
            Action::new(SCOPE, show)
                .with_label(self.title())
                .with_icon(enzui_core::Icon::named("info")),
        )
    }

    fn title(self) -> String {
        enzui_core::localized!("enzui-about-dialog-about","name"=>self.name.to_owned())
    }

    /// The Settings host supplies scrolling and navigation.
    pub fn page<'a, M: Clone + 'a>(self, visit: impl Fn(AboutLink) -> M + 'a) -> Element<'a, M> {
        container(self.rows().map(visit))
            .padding(iced::Padding::ZERO.top(18.).bottom(12.))
            .into()
    }

    /// Present over the application using the shared modal focus scope.
    pub fn host<'a, M: Clone + 'a>(
        self,
        open: bool,
        background: Element<'a, M>,
        dispatch: impl Fn(AboutAction) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let surface = open.then(|| {
            let scroll = enz_scroll_view(
                self.rows()
                    .map(move |link| dispatch(AboutAction::Visit(link))),
            )
            .height(Length::Fill);
            let body = CappedDialogBody::new(vec![], scroll, vec![], 0., 540.);
            enz_modal_surface(body.into_element())
                .width(388)
                .padding(28.)
                .on_dismiss(move || {
                    dispatch(AboutAction::Modal(ModalHostEvent::Dismissed(
                        DismissCause::CloseButton,
                    )))
                })
                .into_element()
        });
        enz_modal_host(background, surface, move |event| {
            dispatch(AboutAction::Modal(event))
        })
        .scope(presentation_scope_id(SCOPE))
        .label(self.title())
        .into_element()
    }

    fn rows(self) -> Element<'static, AboutLink> {
        let icon = svg(svg::Handle::from_memory(self.icon))
            .width(52)
            .height(52);
        let detail = |label: String, value: Element<'static, AboutLink>| {
            row![
                enz_text(label).tone(TextTone::Muted),
                Space::new().width(Length::Fill),
                value
            ]
            .align_y(Center)
            .spacing(4)
            .padding([10, 14])
        };
        let rule = || {
            container(Space::new())
                .width(Length::Fill)
                .height(1)
                .style(|theme| {
                    container::Style::default()
                        .background(crate::theme_lookup::palette(theme).border)
                })
        };
        let link = |id: &'static str, label: String, url: &'static str| {
            enz_link(label, url, move |_| AboutLink(url))
                .id(iced::advanced::widget::Id::new(id))
                .tone(LinkTone::Text)
                .external(true)
                .external_glyph_size(13.)
                .external_annotation(text("enzui-about-browser"))
                .into_element()
        };
        let details = column![
            detail(
                text("enzui-about-version"),
                enz_text(self.version)
                    .size(TextSize::Headline)
                    .into_element()
            ),
            rule(),
            detail(
                text("enzui-about-license"),
                enz_text(self.license).into_element()
            ),
            rule(),
            detail(
                text("enzui-about-dialog-website"),
                link("about-website", "enzim.dev".into(), "https://enzim.dev")
            ),
            rule(),
            detail(
                text("enzui-about-development"),
                link("about-source", text("enzui-about-source"), self.repository)
            )
        ];
        column![
            row![icon, enz_text(self.name).size(TextSize::Title2)]
                .align_y(Center)
                .spacing(12),
            Space::new().height(12),
            enz_text(self.description),
            Space::new().height(20),
            container(details).style(|theme| container::Style::default()
                .background(crate::theme_lookup::palette(theme).surface_alt)
                .border(iced::border::rounded(14)))
        ]
        .width(Length::Fill)
        .into()
    }
}
