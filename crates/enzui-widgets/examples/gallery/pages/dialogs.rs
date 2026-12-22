use crate::*;
use enzui_core::placement::{Alignment, Side};
use enzui_widgets::file_icon::FileIconQuery;
use enzui_widgets::{MenuButtonKind, dialog_action, enz_file_card, enz_file_preview};
use iced::widget::{column, container, row};

const MENU_KINDS: [MenuButtonKind; 3] = [
    MenuButtonKind::Default,
    MenuButtonKind::Flat,
    MenuButtonKind::Toolbar,
];
const MENU_KIND_NAMES: &[&str] = &["Default", "Flat", "Toolbar"];
const SIDES: [Side; 4] = [Side::Bottom, Side::Top, Side::Left, Side::Right];
const SIDE_NAMES: &[&str] = &["Bottom", "Top", "Left", "Right"];
const ALIGNMENTS: [Alignment; 3] = [Alignment::Start, Alignment::Center, Alignment::End];
const ALIGNMENT_NAMES: &[&str] = &["Start", "Center", "End"];

impl Gallery {
    pub(crate) fn dialogs_page(&self) -> Element<'_, Message> {
        let k = &self.knobs;
        let menu_kind = k.pick("menu.kind", 0);
        let side = k.pick("popover.side", 0);
        let alignment = k.pick("popover.alignment", 0);
        let destructive = k.flag("confirm.destructive", true);
        let confirm = k.text("confirm.label", "Delete");
        column![
            self.specimen(
                "enz_menu_button",
                "A button that opens a menu of commands. The core MenuModel lists them; apply_event() tracks the open state.",
                column![
                    enzui_widgets::enz_menu_button("File", &self.menu, &self.menu_state, Message::Menu)
                        .kind(MENU_KINDS[menu_kind])
                        .into_element(),
                    enz_text(self.last_action.clone()).into_element(),
                ]
                .spacing(12),
            )
            .controls([k.pick_control("menu.kind", "Kind", MENU_KIND_NAMES, 0)])
            .code(
                &code("enzui_widgets", "enz_menu_button")
                    .arg(quoted("File"))
                    .arg("&self.menu")
                    .arg("&self.menu_state")
                    .arg("Message::Menu")
                    .variant(
                        menu_kind != 0,
                        "kind",
                        "enzui_widgets",
                        "MenuButtonKind",
                        MENU_KIND_NAMES[menu_kind],
                    ),
            )
            .into_element(),
            self.specimen(
                "enz_popover",
                "Floating content anchored to a trigger, closed by Escape or a click outside. The app says whether it is open.",
                row![
                    enzui_widgets::popover::enz_popover(
                        enz_button("Share", Message::Share).into_element(),
                        self.share_open.then(|| {
                            column![
                                enz_text("Share “Quarterly report”").into_element(),
                                enz_text_field("Name or email", "", &self.name, Message::Name)
                                    .into_element(),
                                enz_checkbox(self.agree, "Can edit", Message::Agree).into_element(),
                            ]
                            .spacing(10)
                            .width(260)
                            .into()
                        }),
                        || Message::ShareClosed,
                    )
                    .side(SIDES[side])
                    .alignment(ALIGNMENTS[alignment])
                    .label("Share")
                    .into_element()
                ]
                .padding(iced::Padding::ZERO.left(if side == 2 { 280 } else { 0 })),
            )
            .controls([
                k.pick_control("popover.side", "Side", SIDE_NAMES, 0),
                k.pick_control("popover.alignment", "Alignment", ALIGNMENT_NAMES, 0),
            ])
            .code(
                &code("enzui_widgets::popover", "enz_popover")
                    .arg("enz_button(\"Share\", Message::Share).into_element()")
                    .arg("self.share_open.then(|| share_form())")
                    .arg("|| Message::ShareClosed")
                    .variant(side != 0, "side", "enzui_core::placement", "Side", SIDE_NAMES[side])
                    .variant(
                        alignment != 0,
                        "alignment",
                        "enzui_core::placement",
                        "Alignment",
                        ALIGNMENT_NAMES[alignment],
                    )
                    .set("label", quoted("Share")),
            )
            .into_element(),
            self.specimen(
                "enz_about_dialog",
                "The standard About window: name, version, credits, licence and links. It hosts itself over the page while open.",
                enz_button("About the gallery", Message::OpenAbout).into_element(),
            )
            .code_text(
                "use enzui_widgets::about_dialog::enz_about_dialog;\n\n\
                 // Wraps the whole window body; shows while self.about is true.\n\
                 enz_about_dialog(self.about, \"enzUI gallery\")\n    \
                     .icon(\"layout-grid\")\n    \
                     .version(\"0.1.0\")\n    \
                     .developer(\"The enzUI developers\")\n    \
                     .website(\"https://example.org/enzui\")\n    \
                     .license(\"MIT OR Apache-2.0\")\n    \
                     .into_host_with(body, Message::About)",
            )
            .into_element(),
            self.specimen(
                "enz_confirm_dialog",
                "Asks before an action that cannot be undone. A destructive one colours the confirm button.",
                column![
                    enz_button("Delete file…", Message::OpenDialog)
                        .kind(if destructive { ButtonKind::Destructive } else { ButtonKind::Primary })
                        .into_element(),
                    enz_text(self.last_action.clone()).into_element(),
                ]
                .spacing(12),
            )
            .controls([
                k.text_control("confirm.label", "Confirm label", "Delete"),
                k.flag_control("confirm.destructive", "Destructive", true),
            ])
            .code(
                &code("enzui_widgets::confirm_dialog", "enz_confirm_dialog")
                    .arg(quoted("Delete “report.pdf”?"))
                    .arg(quoted("The file is moved to the trash."))
                    .arg("&state")
                    .arg("Message::Dialog")
                    .set("confirm_label", quoted(confirm))
                    .set_if(destructive, "destructive", "true")
                    .set("into_host", "body")
                    .end(None),
            )
            .into_element(),
            self.task_dialog_specimen(),
            self.properties_specimen(),
            self.settings_specimen(),
            self.comparison_specimen(),
        ]
        .spacing(32)
        .into()
    }

    fn task_dialog_specimen(&self) -> Element<'_, Message> {
        let k = &self.knobs;
        let title = k.text("task.title", "Add account");
        let width = k.number("task.width", 420.0);
        let dialog = enzui_widgets::task_dialog::enz_task_dialog(title)
            .subtitle("Enter the address and password you use to sign in.")
            .width(width)
            .content(
                enzui_widgets::form::enz_form(vec![
                    enzui_widgets::form::form_field(
                        "Name",
                        enz_text_field("", "Your name", &self.name, Message::Name)
                            .aria_label("Name")
                            .into_element(),
                    ),
                    enzui_widgets::form::form_row(
                        enz_checkbox(self.agree, "Check for new messages", Message::Agree)
                            .into_element(),
                    ),
                ])
                .inset(enzui_widgets::surface_stack::SpaceToken::None)
                .into_element(),
            )
            .action(dialog_action("Set up by hand", Message::Clicked("Set up by hand")).leading())
            .action(dialog_action("Cancel", Message::Clicked("Cancel")))
            .action(dialog_action("Add", Message::Clicked("Add")).kind(ButtonKind::Accent));
        self.specimen(
            "enz_task_dialog",
            "One task or question in a small window over the one it came from. Its buttons become equal cells when their labels don’t fit one line.",
            container(dialog.into_surface()).width(iced::Length::Fill.max(width)),
        )
        .controls([
            k.text_control("task.title", "Title", "Add account"),
            k.number_control("task.width", "Width", 220.0..=480.0, 10.0, 420.0),
        ])
        .code(
            &code("enzui_widgets::task_dialog", "enz_task_dialog")
                .arg(quoted(title))
                .set("subtitle", quoted("Enter the address and password you use to sign in."))
                .set("content", "form")
                .set("action", "dialog_action(\"Cancel\", Message::Cancel)")
                .set(
                    "action",
                    "dialog_action(\"Add\", Message::Add).kind(ButtonKind::Accent)",
                )
                .set("into_host", "body, Message::Dialog")
                .end(None),
        )
        .into_element()
    }

    fn properties_specimen(&self) -> Element<'_, Message> {
        let k = &self.knobs;
        let page = k.pick("properties.page", 0);
        let picture = k.flag("properties.picture", true);
        let low = k.flag("properties.low", false);
        let rows = |rows: &[(&str, &str)]| -> Element<'_, Message> {
            column(rows.iter().map(|(label, value)| {
                enzui_widgets::labeled_content::enz_labeled_content(*label)
                    .value(*value)
                    .into_element()
            }))
            .width(iced::Length::Fill)
            .into()
        };
        let dialog = enzui_widgets::properties_dialog::enz_properties_dialog(
            "Evening hills.jpg",
            enz_file_preview(FileIconQuery::file_name("Evening hills.jpg"))
                .thumbnail(picture.then(|| self.photo.clone())),
            iced::Size::new(800.0, if low { 480.0 } else { 800.0 }),
            |index| Message::Knob("properties.page", Knob::Pick(index)),
        )
        .summary("JPEG image · 43.7 kB")
        .page(
            "general",
            "General",
            rows(&[
                ("Folder", "Pictures"),
                ("Dimensions", "1600 × 1067"),
                ("Modified", "Yesterday, 18:04"),
                ("Opened", "Today, 09:12"),
            ]),
        )
        .page(
            "permissions",
            "Permissions",
            rows(&[("Owner", "Sam"), ("Group", "Family")]),
        )
        .selected(page)
        .on_close(Message::Clicked("Close"), None);
        self.specimen(
            "enz_properties_dialog",
            "What one item is. The picture, name and tabs stay in place, and the height stays that of the tallest tab.",
            container(dialog.into_surface()).width(iced::Length::Fill.max(420.0)),
        )
        .controls([
            k.flag_control("properties.picture", "Picture", true),
            k.flag_control("properties.low", "Low window", false),
        ])
        .code(
            &code("enzui_widgets::properties_dialog", "enz_properties_dialog")
                .arg(quoted("Evening hills.jpg"))
                .arg("enz_file_preview(query).thumbnail(thumbnail)")
                .arg("window")
                .arg("Message::Tab")
                .set("summary", quoted("JPEG image · 43.7 kB"))
                .set("page", "\"general\", \"General\", general")
                .set("page", "\"permissions\", \"Permissions\", permissions")
                .set("selected", "self.tab"),
        )
        .into_element()
    }

    fn settings_specimen(&self) -> Element<'_, Message> {
        use enzui_widgets::settings_dialog::{
            EnzSettingsPresentation, SettingsPage, enz_settings_dialog,
        };
        const PAGES: [&str; 4] = ["general", "folders", "alerts", "about"];
        let k = &self.knobs;
        let page = k.pick("settings.page", 0);
        let narrow = k.flag("settings.narrow", false);
        let rows = |rows: &[(&str, &str)]| -> Element<'_, Message> {
            column(rows.iter().map(|(label, value)| {
                enzui_widgets::labeled_content::enz_labeled_content(*label)
                    .value(*value)
                    .into_element()
            }))
            .width(iced::Length::Fill)
            .into()
        };
        let dialog = enz_settings_dialog::<Message>(
            true,
            iced::Size::new(if narrow { 440.0 } else { 900.0 }, 640.0),
        )
        .page_sidebar()
        .presentation(EnzSettingsPresentation::Dialog)
        .page(
            SettingsPage::new("general", "General").icon("settings"),
            rows(&[("Week starts on", "Monday"), ("Time format", "24-hour")]),
        )
        .page(
            SettingsPage::new("folders", "Folders").icon("folder"),
            rows(&[("Pictures", "1,204 items")]),
        )
        .page(
            SettingsPage::new("alerts", "Notifications").icon("bell"),
            rows(&[("Remind me", "10 minutes before")]),
        )
        .page(
            SettingsPage::new("about", "About")
                .icon("info")
                .at_end(true),
            rows(&[("Version", "1.4")]),
        )
        .selected(PAGES.get(page).copied().unwrap_or_default())
        .on_select(|id| {
            let index = PAGES.iter().position(|page| *page == id).unwrap_or(0);
            Message::Knob("settings.page", Knob::Pick(index))
        });
        let dialog = if k.flag("settings.subpage", false) {
            dialog.subpage(
                "Details",
                Message::Knob("settings.subpage", Knob::Flag(false)),
            )
        } else {
            dialog
        };
        self.specimen(
            "enz_settings_dialog",
            "An app’s settings: the pages on the left, one size for all of them, and a page picker in a narrow window.",
            dialog.into_surface(Some(Box::new(|| Message::Clicked("Close")))),
        )
        .controls([
            k.flag_control("settings.narrow", "Narrow window", false),
            k.flag_control("settings.subpage", "Subpage", false),
        ])
        .code(
            &code("enzui_widgets::settings_dialog", "enz_settings_dialog")
                .arg("self.settings_open")
                .arg("window")
                .set("page_sidebar", "")
                .set(
                    "page",
                    "SettingsPage::new(\"general\", \"General\").icon(\"settings\"), general",
                )
                .set("page", "about_page(), about")
                .set("selected", "self.page")
                .set("on_select", "Message::Page"),
        )
        .into_element()
    }

    fn comparison_specimen(&self) -> Element<'_, Message> {
        let k = &self.knobs;
        let width = k.number("comparison.width", 440.0);
        self.specimen(
            "enz_file_comparison",
            "Two files to choose between, with a picture where there is one and the type’s icon otherwise. Narrow windows stack the cards.",
            container(enzui_widgets::file_preview::enz_file_comparison(
                enz_file_card(
                    "Already in Downloads",
                    enz_file_preview(FileIconQuery::file_name("holiday.jpg"))
                        .thumbnail(Some(self.photo.clone())),
                )
                .detail("Yesterday, 18:04")
                .detail("JPEG image · 43.7 kB"),
                enz_file_card(
                    "The one you’re copying",
                    enz_file_preview(FileIconQuery::file_name("holiday.zip")),
                )
                .detail("Today, 09:12")
                .detail("Zip archive · 1.2 MB"),
            ))
            .width(iced::Length::Fill.max(width)),
        )
        .controls([k.number_control("comparison.width", "Width", 240.0..=560.0, 10.0, 440.0)])
        .code(
            &code("enzui_widgets::file_preview", "enz_file_comparison")
                .arg("enz_file_card(\"Already in Downloads\", existing).detail(\"43.7 kB\")")
                .arg("enz_file_card(\"The one you’re copying\", incoming).detail(\"1.2 MB\")"),
        )
        .into_element()
    }
}
