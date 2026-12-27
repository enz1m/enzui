# Changelog

## Unreleased

- Drop a touch that repeats the tap which closed a dialog, sheet or menu, so a double tap on Close does not press what was behind it.
- Draw the first frame in the desktop's light or dark look: the theme file is read before the window opens, and `ENZ_COLOR_SCHEME` (`light` or `dark`) gives the look to an app that cannot read it.
- Wrap a long description in a shortcut list instead of cutting it. Virtual lists keep one line.
- `EnzSearchField` results can take their own width (`results_width`), answer the field's arrow and other keys (`on_key`), open on a press (`on_press`) and hold controls whose menus open. The surface has the border and shadow of a menu.
- Open the edit menu on a right click in search, autocomplete, chip, token and one-time code fields too, also while search results show. Commands that would do nothing are disabled, typing closes the menu, and a revealed password field no longer offers Cut and Copy.
- A password cannot be copied, cut or dragged out of its field while it is shown, and is not offered to a middle click or the input method. `EnzTextField::secret` gives a text field with its own reveal toggle the same.
- Never take an emoji font for monospace text, which spread the digits of line numbers apart.
- Give the hours outside the working day in a schedule the hue of the page.
- Draw the event dots of a small month calendar as round dots inside their day.
- Draw images, icons and rectangles on whole pixels without a graphics card, so ones that touch leave no line between them and icons sit where they do with one.
- Keep the state of a widget, such as the caret in a field, when a sibling before it comes or goes.
- Fade the last visible rows of a menu or a list of choices when more of it lies above or below. The rows reached with the keyboard stay clear of the fade.
- Keep menus a small distance from the left and right window edges.
- Mark the first row of a menu when Tab brings the focus to it.
- Give a tab whose label nearly fills its cell some room from the tabs beside it, when the strip fills its width.
- Keep a name and the quotation marks around it on one line. Localized text has isolation marks around its values only when some of it runs right to left.
- Give a phone's pages one title bar: a single line of the same height, inset and title size on every screen, at most two actions with the rest in the menu, and actions fold before a title is shortened. `phone::enz_root_header` replaces `phone::enz_large_title`; `EnzTitleBar::phone_large_title` is gone.
- Add `scroll_edge`, a line under a phone's title bar while the page is scrolled beneath it.
- Add `EnzTitleBar::file_name_title` (a long file name loses its middle, not its extension), `EnzTitleBar::on_title_press`, `ActionItem::priority` and `EnzComboBox::as_title`.
- Add `app_shell::titlebar_island_actions_width`, the width of the icon buttons that fit on a titlebar island.
- Grow toolbar icons, the sidebar button, window controls and close buttons with the desktop text size, and the arrows of menu buttons and tree rows and the small icons in date, password and chip fields. `EnzToolbarIcon::size` takes sizes at 100% text. `window_controls::default_control_size`, `window_control_button::default_control_size`, `default_icon_size`, `modal_surface::close_control_size` and `close_icon_size` replace the constants of the same names.
- Grow the icon and the arrow of an expander, the arrow of a disclosure row and the icon of a toast with the desktop text size, as buttons and sidebar rows do.
- Let a title row grow with the desktop text size, so a field in it keeps its distance from the window edge. `title_bar::titlebar_height` gives the height.
- Show no tooltip on the Close, Minimize and Maximize buttons of a window. Their accessible names stay, and `EnzWindowControls::tooltips` turns the tooltips on.
- Add `EnzFindReplaceBar::can_replace_all`, for a scope that reaches past the matches in view.
- Files with form feeds or terminal colours count as text, not as binary.
- Saving over a write-protected file is refused. It used to be replaced without a word.
- Keep the caret where typing left it when a message above a field comes or goes. The first letter typed could end up last, also in password fields. Text areas and buttons keep focus as well.
- Keep a row in the accessibility tree while a window-level context menu host shows its menu.
- Add `EnzPreferencesRow::radio`, a settings row that is one choice of several and can have buttons of its own.
- Add `EnzSettingsDialog::subpage`, a page opened from within a settings page, with its own title and a Back button, and `EnzSettingsDialog::pinned` for content that stays above the scrolling part of a page.
- Add `EnzMenuItem::attention` and `EnzMenuRow::attention`, a dot in the accent colour on a menu row whose subject wants attention.
- Add `EnzMenu::inline`, the rows of a menu laid straight on a panel.
- Add `EnzChatBubble::reactions`, which rests reactions on a bubble's lower edge and keeps them in the scrolled page.
- Let the value of a text pair take more width when the text is larger.
- Add `EnzComboBox::titlebar` and `EnzViewSwitcher::titlebar`, which give a selector in the title bar the height of the search field beside it.
- Let a search provider take text the user typed for a result (`SearchProvider::takes_text`, `SearchActivation::text`) and be asked before anything is typed. `SingleInstance` can serve one too.
- Add `EnzSettingsDialog::page_sidebar`, a settings window with its pages on the left and one size for every page, and a page picker in a narrow window.
- Add `EnzEditableShortcuts::card`, the shortcut rows in one card for a page that shows its own title.
- Add `enz_row_section` and `enz_row_page`: a title above and a note below a row card, and a settings page of such sections. Row card lines start where the rows' labels do.
- Show up to eight options of a combo box before its list scrolls.
- End hover, tooltips and the pressed state of clickable rows when a reorder drag starts, instead of leaving them on after the drop.
- Add `FadeTooltip::insets` to keep a tooltip clear of a window's transparent margin.
- Add `task_dialog`, a titled window for one task or question over the window it came from, and `dialog_actions`, whose buttons become equal cells when their labels don't fit one line.
- Add `properties_dialog`, with a picture, a name and tabs that stay in place while the content below changes, and `steady_pages`, which keeps the height of the tallest tab.
- Add `file_preview`: a file's thumbnail or type icon in a fixed area, as a card with details, or as two cards to compare.
- Add `row_card`, settings rows in one filled card with a line between them, and `EnzPreferencesRow::trailing` for a menu or button after a row's switch.
- Add `form_break` to set groups of form rows apart, keep a caption beside the first line of its controls, and move controls that share a row below each other when one would be too narrow to read.
- Add `EnzImageFit::ScaleDown` and `DateStyle::MediumWeekday`.
- Make date fields and the calendar follow the desktop text size.
- Widen menus with the desktop text size.
- Move a banner's action below its text when they would crowd each other, starting where the text starts.
- Give an expander with a subtitle a taller header, and a card expander's content the same inset on every side.
- Show matching files sooner when typing in a large file chooser folder.
- Start apps sooner on systems with large font collections.
- Speed up Replace All in large editable documents with many matches.
- Start apps with less memory: software rendering fills a clip mask only when a primitive samples it, and the GPU gradient pipeline is created on first use.
- Parse built-in translations only when a lookup reaches them.
- Stop waking windows that no longer show an external frame source.

- Keep a translucent animated child inside its scroll view when a replayed frame shows it where it was last drawn.

- Publish text areas to screen readers as multi-line text, and offer no character edits on an area whose full text is too large for the accessibility tree.

- Dim disabled toolbar icons from the enabled rest ink, so they read clearly dimmer than enabled icons.
- Add `EnzPreferencesRow::disclosure` for rows that expand in place, such as "Show 3 more", with a down or up chevron instead of the drill-in arrow.
- Keep a toast description's trailing inset as wide as its leading one when the toast has a close button or actions.
- Save new files through Flatpak Documents portal grants that use opaque IDs or a runtime mount alias.

- Follow the enzimOS shared theme live inside Flatpak through the desktop Settings portal.

- Keep two-finger zoom active when another touch ends, and use the current finger positions when a pinch begins.
- Keep touch scrolling in a windowed list while it can move.

- Resolve filename MIME types faster in large directory listings, including names that need multiple wildcard checks.
- Read the desktop Settings portal in one call, and ask a portal that fails to start only once.
- Refresh desktop settings when the Settings portal starts or restarts, using local defaults for settings the new portal does not supply.
- End slider and range slider fills at the thumb's outer edge, so a round thumb covers the fill's rounded end and a translucent thumb shows the fill ending at its outline.
- Leave the slider fill unpainted while an opaque thumb as thick as the track covers all of it, so the thumb's edge shows no accent fringe at the minimum.

- Add local Writing Tools requests to enzui-ai with cancellation and partial text previews.

- Let file browsers report pointer positions and modifier chords, fit grid thumbnails beside the scrollbar, and announce file metadata and symbolic links.

- Hold either stepper button with a pointer or touch to repeat in progressively shorter intervals.

- Place external images and their software fallbacks at the frame producer’s pixel density.
- Activate switches and switch rows when a touch tap completes.
- Publish atomic saves on kernels that report ENOENT for unnamed file links.

- Respect the desktop middle-click paste preference when offering PRIMARY on Wayland.
- Use less temporary memory when copying images to the Wayland clipboard.

- Bundle the enzim AI and AI chat icons. Use `ai.assistant` for the assistant glyph.

- Reduce redraw and GPU upload work for live terminal output.
- Keep the outgoing page visible through sidebar motion before laying out its replacement.
- Settle expanding and collapsing sections at their final height.
- Let scroll observers subscribe to vertical changes without reacting to width-only relayouts.

## 0.3.0-alpha.1 — 2026-11-21

- Keep button labels from truncating when preferences rows measure their controls.
- Let reorderable lists animate row changes and share a drag host across a scrollable sidebar.
- Let composers grow with wrapped text, forward clipboard paste, and frame their action rail.
- Support compact combo box labels and wider menus, and dismiss menus on outside presses.
- Expose the animated width reveal and forward popups from its visible child.

## 0.2.0-alpha.1 — 2026-11-17

- Update the pinned rendering and accessibility stack to wgpu 30, AccessKit 0.25
  and zbus 5.19, retaining the framework's native and rendering extensions.
- Improve retained GPU frames, external-image reuse and media seek/playback state.
- Align dark input fills, buttons, desktop font sizing and accent handling.
- Add compact preferences pages, group dividers, suffix controls and editable
  formatted steppers; stabilize dialog headers across content-size changes.
- Let menu triggers toggle their popup and outside clicks reach their target.
- Commit inline text edits when focus moves, including keyboard traversal.
- Refine search popovers and resolve uncurated file type names from host metadata.
- Correct the widget catalog API link rejected by strict documentation builds.

## 0.1.0-alpha.1 — 2026-11-08

Initial public source snapshot. The API is alpha and distributed through Git;
no crates.io release is implied.

- Native file sources and MIME-aware drop regions share the default runtime,
  target-specific Copy/Move negotiation, clipped hit-testing, hover tints and
  deferred receipts. Held file gestures can leave scrollable viewports when starting a transfer. Optional document-portal file transfer supports sandbox peers.
- Temporary attachment exports carry a receiver hint; bounded owned snapshots
  keep queued media and imported documents usable after source cleanup.
- Shared theme roles drive rating, presence, badge and table-focus colours,
  plus default titlebar, shell and unpinned row metrics.

- Themed widgets, application shell, menus, dialogs, forms, collections and editors.
- Runtime appearance, typography, localization and reduced-motion preferences.
- Keyboard navigation, focus management and AccessKit accessibility integration.
- GPU and software rendering through the pinned iced fork, with materials,
  rounded clipping, retained presentation and frame diagnostics.
- Wayland clients by default, with additive X11 backend features.
- Optional portals, clipboard, media, resources, credentials and desktop services.
- Examples, public guides and behavior, rendering and security regression tests.

Linux desktops are supported, with Wayland as the primary platform and a reduced
X11 path. See [platform support](docs/platform-support.md) for requirements and
[the release review](docs/release-review.md) for validation and remaining gaps.
