//! What an approval prompt says a call will change, in the app's own words.
//!
//! An agent names an item by id. Before the broker asks the person about a call
//! to a function named in [`AppFunctionRegistry::describe_subjects`], it asks the
//! app, which looks the item up and answers with a [`Subject`]. The approved call
//! carries that subject's version, and
//! [`CenterCall::confirm`](super::CenterCall::confirm) refuses it when the item
//! is no longer the one the person saw.
//!
//! [`AppFunctionRegistry::describe_subjects`]: super::AppFunctionRegistry::describe_subjects

use enzui_center_protocol::mac;
use serde_json::{Value, json};

use super::app_host::CenterFailure;

/// The code a call fails with when its item changed after the person was asked.
pub const TARGET_CHANGED: &str = "target_changed";

/// The code to fail a description with while the app still reads its data. The
/// agent is told to make the same call again.
pub const LOADING: &str = "loading";

const MAX_VALUE_CHARS: usize = 4_000;

/// What a [`Subject`] row is about. The prompt owns the wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectLabel {
    /// Something no other label fits.
    Item,
    /// An email's subject.
    Mail,
    /// Who sent it.
    From,
    /// An email address.
    Address,
    /// A calendar event's title.
    Event,
    /// The calendar an event is in.
    Calendar,
    /// A day and time.
    When,
    /// Which occurrences of a repeating item the call reaches.
    Scope,
    /// A file's name.
    File,
    /// The folder or mailbox the item is in.
    Folder,
    /// A photo.
    Photo,
    /// An album.
    Album,
    /// How much a container holds.
    Contents,
    /// A timer.
    Timer,
    /// An open document.
    Document,
    /// A song.
    Track,
    /// Who performs it.
    Artist,
    /// A setting's title.
    Setting,
    /// The device a setting applies to.
    Device,
    /// The current value.
    Now,
    /// The value after the call.
    After,
    /// The title after the call.
    NewTitle,
    /// The current day and time.
    TimeNow,
    /// The day and time after the call.
    TimeAfter,
    /// The current place.
    PlaceNow,
    /// The place after the call.
    PlaceAfter,
    /// Text the call replaces.
    Replaces,
    /// Where the item moves.
    MoveTo,
    /// One sentence for the person, for a call that only opens the item and
    /// changes nothing in it. The prompt shows it in place of the risk.
    Opens,
}

impl SubjectLabel {
    /// The wire token.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Mail => "mail",
            Self::From => "from",
            Self::Address => "address",
            Self::Calendar => "calendar",
            Self::Event => "event",
            Self::When => "when",
            Self::Scope => "scope",
            Self::File => "file",
            Self::Folder => "folder",
            Self::Photo => "photo",
            Self::Album => "album",
            Self::Contents => "contents",
            Self::Timer => "timer",
            Self::Document => "document",
            Self::Track => "track",
            Self::Artist => "artist",
            Self::Setting => "setting",
            Self::Device => "device",
            Self::Now => "now",
            Self::After => "after",
            Self::NewTitle => "new_title",
            Self::TimeNow => "time_now",
            Self::TimeAfter => "time_after",
            Self::PlaceNow => "place_now",
            Self::PlaceAfter => "place_after",
            Self::Replaces => "replaces",
            Self::MoveTo => "move_to",
            Self::Opens => "opens",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    label: SubjectLabel,
    value: String,
    quoted: bool,
}

/// The existing item a call would change, as the app knows it now.
///
/// ```
/// use enzui_agent::center::{Subject, SubjectLabel};
/// let asked = Subject::new("message-7").quote(SubjectLabel::Mail, "Invoice");
/// let now = Subject::new("message-7").quote(SubjectLabel::Mail, "Invoice, corrected");
/// assert!(now.confirm(Some(&asked.version())).is_err());
/// assert!(asked.confirm(Some(&asked.version())).is_ok());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subject {
    revision: String,
    rows: Vec<Row>,
    complete: bool,
}

impl Subject {
    /// Starts a subject. `revision` identifies the item and every part of its
    /// state that the rows leave out and the person's decision rests on.
    #[must_use]
    pub fn new(revision: impl Into<String>) -> Self {
        Self {
            revision: revision.into(),
            rows: Vec::new(),
            complete: true,
        }
    }

    /// Adds a row in the app's own words, such as a date or a count. Drops the
    /// direction marks and special spaces that translations and dates carry, so
    /// text from anywhere else, such as a path or an address, needs
    /// [`Self::quote`].
    #[must_use]
    pub fn row(self, label: SubjectLabel, value: impl Into<String>) -> Self {
        let value = value
            .into()
            .replace(['\u{2068}', '\u{2069}'], "")
            .replace(['\u{a0}', '\u{202f}'], " ");
        self.push(label, value, false)
    }

    /// Adds a row with a name or text somebody wrote. The prompt puts it in
    /// quotation marks. The broker shortens it and spells out line breaks and
    /// invisible characters, so pass it as it is.
    #[must_use]
    pub fn quote(self, label: SubjectLabel, value: impl Into<String>) -> Self {
        self.push(label, value.into(), true)
    }

    /// Adds the item's title, or `untitled` in the app's own words when it has
    /// none.
    #[must_use]
    pub fn title(self, label: SubjectLabel, title: &str, untitled: &str) -> Self {
        if title.trim().is_empty() {
            self.row(label, untitled)
        } else {
            self.quote(label, title)
        }
    }

    fn push(mut self, label: SubjectLabel, value: String, quoted: bool) -> Self {
        self.rows.push(Row {
            label,
            value,
            quoted,
        });
        self
    }

    /// Marks rows that do not say everything the call does, so the prompt
    /// keeps showing the call's arguments.
    #[must_use]
    pub fn partial(mut self) -> Self {
        self.complete = false;
        self
    }

    /// A digest of the revision and the full rows.
    #[must_use]
    pub fn version(&self) -> String {
        let rows: Vec<_> = self
            .rows
            .iter()
            .map(|row| (row.label.as_str(), &row.value))
            .collect();
        hex::encode(mac::sha256(
            json!([self.revision, rows]).to_string().as_bytes(),
        ))
    }

    /// The result to complete the description with.
    #[must_use]
    pub fn answer(&self) -> Value {
        // The version covers the full text.
        let rows: Vec<_> = self
            .rows
            .iter()
            .map(|row| {
                json!({
                    "label": row.label.as_str(),
                    "value": row.value.chars().take(MAX_VALUE_CHARS).collect::<String>(),
                    "quoted": row.quoted,
                    "cut": row.value.chars().nth(MAX_VALUE_CHARS).is_some(),
                })
            })
            .collect();
        json!({"rows": rows, "complete": self.complete, "version": self.version()})
    }

    /// Checks that this is still what the person approved.
    /// [`CenterCall::confirm`](super::CenterCall::confirm) calls it for a call
    /// at hand; use this where the call itself is out of reach. A call that
    /// showed nobody an item carries no version and passes.
    ///
    /// # Errors
    /// [`TARGET_CHANGED`] when the item differs from the approved one.
    pub fn confirm(&self, approved: Option<&str>) -> Result<(), CenterFailure> {
        if approved.is_none_or(|approved| approved == self.version()) {
            return Ok(());
        }
        Err(CenterFailure::new(
            TARGET_CHANGED,
            "The item changed after the person was asked, so nothing was done. Read it again before asking again.",
        ))
    }
}
