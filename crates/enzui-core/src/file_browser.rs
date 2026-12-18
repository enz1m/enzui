//! Headless file-browser listing, classification, filtering, and sorting.
//!
//! The model performs no I/O: callers supply entries and enforce filesystem policy. Defaults are folders first, ascending name order in the `LC_COLLATE` language with digit runs by value, and hidden files excluded. Name queries match without case or accents ([`crate::text_fold`]), and [`FileBrowserModel::visible`] reuses the current projection until its inputs change.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::drag::ItemId;
use crate::list_selection::ClickModel;

use enzui_icons::file_type::{FileTypeTable, icon_for_mime};
use enzui_icons::mime::Certainty;

/// Filesystem kind supplied by the listing host.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum EntryKind {
    /// A directory.
    Directory,
    /// A regular file.
    File,
    /// A symbolic link whose target is not a directory, or is broken.
    ///
    /// Hosts report links to directories as [`EntryKind::Directory`] so navigation and folder grouping follow target behavior.
    Symlink,
}

/// A host-supplied entry in a file-browser listing.
///
/// MIME type and glyph are derived by [`FileEntry::classify`], while [`FileEntry::icon_name`] also supports unclassified entries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    /// The full path. Used as the entry's stable identity.
    pub path: PathBuf,
    /// The display name (the base name).
    pub name: String,
    /// What the entry is.
    pub kind: EntryKind,
    /// Size in bytes. Meaningless for a directory; hosts conventionally pass 0.
    pub size: u64,
    /// Last-modified time, when the host could read one.
    pub modified: Option<SystemTime>,
    /// Resolved MIME type, or `None` until classification; [`FileEntry::icon_name`] can classify lazily for display.
    pub mime: Option<String>,
    /// How the MIME type was determined. `None` while `mime` is `None`.
    pub certainty: Option<Certainty>,
    link: bool,
    broken_link: bool,
}

impl FileEntry {
    /// A regular file entry.
    pub fn file(path: impl Into<PathBuf>, name: impl Into<String>, size: u64) -> Self {
        Self {
            path: path.into(),
            name: name.into(),
            kind: EntryKind::File,
            size,
            modified: None,
            mime: None,
            certainty: None,
            link: false,
            broken_link: false,
        }
    }

    /// A directory entry.
    pub fn directory(path: impl Into<PathBuf>, name: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            name: name.into(),
            kind: EntryKind::Directory,
            size: 0,
            modified: None,
            mime: None,
            certainty: None,
            link: false,
            broken_link: false,
        }
    }

    /// A symbolic link whose target is not a directory.
    pub fn symlink(path: impl Into<PathBuf>, name: impl Into<String>, size: u64) -> Self {
        Self {
            path: path.into(),
            name: name.into(),
            kind: EntryKind::Symlink,
            size,
            modified: None,
            mime: None,
            certainty: None,
            link: true,
            broken_link: false,
        }
    }

    /// Builder: attach a modification time.
    #[must_use]
    pub fn with_modified(mut self, modified: SystemTime) -> Self {
        self.modified = Some(modified);
        self
    }

    /// Records link metadata without changing the resolved entry kind.
    ///
    /// The target is marked broken only when `link` is true.
    #[must_use]
    pub fn with_link(mut self, link: bool, broken: bool) -> Self {
        self.link = link;
        self.broken_link = link && broken;
        self
    }

    /// Reports symbolic links even when their targets are classified as directories.
    pub fn is_link(&self) -> bool {
        self.link || self.kind == EntryKind::Symlink
    }

    /// Whether this link's target was unavailable during enumeration.
    pub fn is_broken_link(&self) -> bool {
        self.broken_link
    }

    /// Returns whether the display name follows the Unix dotfile convention.
    pub fn is_hidden(&self) -> bool {
        self.name.starts_with('.')
    }

    /// Returns whether activation should navigate into this entry.
    ///
    /// Only [`EntryKind::Directory`] is navigable; hosts classify directory symlinks as directories.
    pub fn is_navigable(&self) -> bool {
        matches!(self.kind, EntryKind::Directory)
    }

    /// Populates MIME type and certainty from `table`.
    ///
    /// Directories receive `inode/directory` instead of filename-based classification.
    pub fn classify(&mut self, table: &FileTypeTable) {
        match self.kind {
            EntryKind::Directory => {
                self.mime = Some("inode/directory".to_owned());
                self.certainty = Some(Certainty::FilenameLiteral);
            }
            EntryKind::Symlink => {
                self.mime = Some("inode/symlink".to_owned());
                self.certainty = Some(Certainty::FilenameLiteral);
            }
            EntryKind::File => {
                let c = table.classify(&self.name);
                self.mime = Some(c.mime);
                self.certainty = Some(c.certainty);
            }
        }
    }

    /// Returns the bundled Lucide glyph for this entry.
    ///
    /// Directory and symlink kind takes precedence over MIME; unclassified regular files are classified against the host table on demand.
    pub fn icon_name(&self) -> &'static str {
        if self.is_link() {
            return FileTypeTable::SYMLINK_ICON;
        }
        match self.kind {
            EntryKind::Directory => FileTypeTable::DIRECTORY_ICON,
            EntryKind::Symlink => FileTypeTable::SYMLINK_ICON,
            EntryKind::File => match &self.mime {
                Some(mime) => icon_for_mime(mime),
                None => FileTypeTable::host().icon_name(&self.name),
            },
        }
    }

    /// Returns the stable selection and drag id derived losslessly from the native path.
    pub fn id(&self) -> ItemId {
        ItemId::from_path(&self.path)
    }

    /// Returns the ASCII-lowercased extension without its dot, or `None` for names without one and dotfiles with no second dot.
    pub fn extension(&self) -> Option<String> {
        let (stem, extension) = self.name.rsplit_once('.')?;
        if stem.is_empty() || extension.is_empty() {
            return None;
        }
        Some(extension.to_ascii_lowercase())
    }
}

/// Purpose-level filtering applied independently of hidden-file and query filters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum EntryFilter {
    /// Everything the host listed.
    #[default]
    All,
    /// Directories only — the folder-picker case.
    DirectoriesOnly,
    /// All non-directory entries, including file symlinks.
    FilesOnly,
    /// Directories plus non-directory entries whose ASCII-lowercased extension is allowed; directories remain visible for navigation.
    Extensions(Vec<String>),
}

impl EntryFilter {
    /// Builds an extension allowlist, ASCII-lowercasing entries and stripping an optional leading dot.
    pub fn extensions<I, S>(exts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        EntryFilter::Extensions(
            exts.into_iter()
                .map(|e| e.as_ref().trim_start_matches('.').to_ascii_lowercase())
                .collect(),
        )
    }

    /// Whether `entry` passes this filter.
    pub fn accepts(&self, entry: &FileEntry) -> bool {
        let is_dir = matches!(entry.kind, EntryKind::Directory);
        match self {
            EntryFilter::All => true,
            EntryFilter::DirectoriesOnly => is_dir,
            EntryFilter::FilesOnly => !is_dir,
            EntryFilter::Extensions(allowed) => {
                is_dir || entry.extension().is_some_and(|ext| allowed.contains(&ext))
            }
        }
    }
}

/// What a listing is ordered by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortKey {
    /// The display name, compared naturally (see [`natural_cmp`]).
    #[default]
    Name,
    /// Size in bytes.
    Size,
    /// Last-modified time; in ascending order, entries with no timestamp sort first.
    Modified,
    /// The resolved MIME type, compared naturally. Groups files of a kind.
    Kind,
}

impl SortKey {
    /// A short column label.
    pub fn label(self) -> String {
        match self {
            SortKey::Name => crate::localization::text("enzui-file-browser-name"),
            SortKey::Size => crate::localization::text("enzui-file-browser-size"),
            SortKey::Modified => crate::localization::text("enzui-file-browser-modified"),
            SortKey::Kind => crate::localization::text("enzui-file-browser-type"),
        }
    }
}

/// Ascending or descending.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SortDirection {
    /// A→Z, smallest first, oldest first.
    #[default]
    Ascending,
    /// The reverse.
    Descending,
}

impl SortDirection {
    /// The other direction.
    #[must_use]
    pub fn flipped(self) -> Self {
        match self {
            SortDirection::Ascending => SortDirection::Descending,
            SortDirection::Descending => SortDirection::Ascending,
        }
    }

    /// Returns whether the direction is ascending.
    pub fn is_ascending(self) -> bool {
        matches!(self, SortDirection::Ascending)
    }
}

/// A headless model that derives filtered and sorted rows from a host-supplied listing without performing I/O.
#[derive(Debug, Clone)]
pub struct FileBrowserModel {
    entries: std::sync::Arc<[FileEntry]>,
    show_hidden: bool,
    filter: EntryFilter,
    query: String,
    sort_key: SortKey,
    direction: SortDirection,
    folders_first: bool,
    /// Sorts names in the user's language; `None` falls back to [`natural_cmp`].
    collator: Option<std::sync::Arc<crate::localization::Collator>>,
    /// The visible rows' indices in display order, made on first use after
    /// any change to what decides them.
    visible: std::sync::OnceLock<std::sync::Arc<[usize]>>,
    queryless: std::sync::OnceLock<std::sync::Arc<[usize]>>,
}

impl Default for FileBrowserModel {
    fn default() -> Self {
        Self::new()
    }
}

impl FileBrowserModel {
    /// Creates an empty model with folders first, ascending name order in the
    /// `LC_COLLATE` language (digit runs by value), hidden files off, and no
    /// purpose or query filter.
    pub fn new() -> Self {
        let collation = crate::localization::category_locale_from_env(
            crate::localization::LocaleCategory::Collate,
            |key| std::env::var(key).ok(),
        )
        .unwrap_or_default();
        let mut model = Self {
            entries: Default::default(),
            show_hidden: false,
            filter: EntryFilter::All,
            query: String::new(),
            sort_key: SortKey::Name,
            direction: SortDirection::Ascending,
            folders_first: true,
            collator: None,
            visible: std::sync::OnceLock::new(),
            queryless: std::sync::OnceLock::new(),
        };
        model.set_collation_locale(&collation);
        model
    }

    /// Sorts names in `locale`'s order, digit runs by value.
    pub fn set_collation_locale(&mut self, locale: &crate::localization::Locale) {
        self.invalidate_order();
        self.collator = locale
            .collator(crate::localization::Collation::NATURAL)
            .ok()
            .map(std::sync::Arc::new);
    }

    /// Compares two names: the locale's order, then [`natural_cmp`] so
    /// distinct names never compare equal.
    fn name_cmp(&self, a: &str, b: &str) -> Ordering {
        match &self.collator {
            Some(collator) => collator.compare(a, b).then_with(|| natural_cmp(a, b)),
            None => natural_cmp(a, b),
        }
    }

    /// Replaces the listing and classifies every entry with the host MIME table.
    pub fn set_entries(&mut self, entries: Vec<FileEntry>) {
        self.set_entries_with(entries, FileTypeTable::host());
    }

    /// Replaces the listing and classifies entries with an explicit MIME table.
    pub fn set_entries_with(&mut self, mut entries: Vec<FileEntry>, table: &FileTypeTable) {
        for e in &mut entries {
            e.classify(table);
        }
        self.set_classified_entries(entries);
    }

    /// Replaces the listing with entries whose types were resolved by the caller.
    pub fn set_classified_entries(&mut self, entries: Vec<FileEntry>) {
        self.invalidate_order();
        self.entries = entries.into();
    }

    /// Returns the full classified listing without visibility filtering or sorting.
    pub fn entries(&self) -> &[FileEntry] {
        &self.entries
    }

    /// Whether dotfiles are shown.
    pub fn show_hidden(&self) -> bool {
        self.show_hidden
    }

    /// Show or hide dotfiles.
    pub fn set_show_hidden(&mut self, show: bool) {
        self.invalidate_order();
        self.show_hidden = show;
    }

    /// The active purpose filter.
    pub fn filter(&self) -> &EntryFilter {
        &self.filter
    }

    /// Set the purpose filter.
    pub fn set_filter(&mut self, filter: EntryFilter) {
        self.invalidate_order();
        self.filter = filter;
    }

    /// The active name query.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Sets a case-insensitive substring query; an empty query disables name filtering.
    ///
    /// The query is stored verbatim for redisplay and normalized only during [`Self::visible`].
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.visible.take();
        self.query = query.into();
    }

    /// The active sort key.
    pub fn sort_key(&self) -> SortKey {
        self.sort_key
    }

    /// The active sort direction.
    pub fn direction(&self) -> SortDirection {
        self.direction
    }

    /// Whether directories are grouped ahead of files.
    pub fn folders_first(&self) -> bool {
        self.folders_first
    }

    /// Group directories ahead of files, or do not.
    pub fn set_folders_first(&mut self, folders_first: bool) {
        self.invalidate_order();
        self.folders_first = folders_first;
    }

    /// Sets the sort key and direction without toggling when the key is already active.
    pub fn set_sort(&mut self, key: SortKey, direction: SortDirection) {
        self.invalidate_order();
        self.sort_key = key;
        self.direction = direction;
    }

    /// Toggles direction for the active key, or selects a different key in ascending order.
    pub fn toggle_sort(&mut self, key: SortKey) {
        self.invalidate_order();
        if self.sort_key == key {
            self.direction = self.direction.flipped();
        } else {
            self.sort_key = key;
            self.direction = SortDirection::Ascending;
        }
    }

    /// Returns rows after hidden, purpose, and normalized-query filtering, sorted in display order.
    pub fn visible(&self) -> Vec<&FileEntry> {
        self.visible_order()
            .iter()
            .map(|&index| &self.entries[index])
            .collect()
    }

    fn invalidate_order(&mut self) {
        self.visible.take();
        self.queryless.take();
    }

    fn visible_order(&self) -> &[usize] {
        if self.query.is_empty() {
            return self.queryless.get_or_init(|| self.sorted_order().into());
        }

        self.visible.get_or_init(|| {
            let Some(order) = self.queryless.get() else {
                return self.sorted_order().into();
            };
            // Preserve the stable display order without sorting the matching subset again.
            let mut matching = vec![false; self.entries.len()];
            let mut count = 0;
            for (index, _) in self.passing() {
                matching[index] = true;
                count += 1;
            }
            if count == order.len() {
                return std::sync::Arc::clone(order);
            }
            let mut visible = Vec::with_capacity(count);
            visible.extend(order.iter().copied().filter(|&index| matching[index]));
            visible.into()
        })
    }

    fn sorted_order(&self) -> Vec<usize> {
        let mut rows: Vec<(usize, &FileEntry)> = self.passing().collect();

        let folders_first = self.folders_first;
        let key = self.sort_key;
        let ascending = self.direction.is_ascending();
        rows.sort_by(|(_, a), (_, b)| {
            if folders_first {
                let group = dir_rank(a).cmp(&dir_rank(b));
                if group != Ordering::Equal {
                    // Descending order reverses rows within groups but never reverses the folders-first grouping.
                    return group;
                }
            }
            let cmp = match key {
                SortKey::Name => self.name_cmp(&a.name, &b.name),
                SortKey::Size => a.size.cmp(&b.size),
                SortKey::Modified => a.modified.cmp(&b.modified),
                SortKey::Kind => natural_cmp(mime_of(a), mime_of(b)),
            };
            // Break non-name-key ties by name so input order cannot reshuffle equal rows.
            let cmp = cmp.then_with(|| self.name_cmp(&a.name, &b.name));
            if ascending { cmp } else { cmp.reverse() }
        });
        rows.into_iter().map(|(index, _)| index).collect()
    }

    /// The number of visible rows.
    pub fn visible_len(&self) -> usize {
        self.visible_order().len()
    }

    /// The entries the hidden, type and query filters let through, with their
    /// indices, in listing order.
    fn passing(&self) -> impl Iterator<Item = (usize, &FileEntry)> {
        // Normalize only the name comparison; preserve original name and path bytes as filesystem identity.
        let query = crate::palette::normalize(&self.query);
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| self.show_hidden || !e.is_hidden())
            .filter(|(_, e)| self.filter.accepts(e))
            .filter(move |(_, e)| {
                query.is_empty() || crate::palette::normalize(&e.name).contains(&query)
            })
    }

    /// Builds a [`ClickModel`] whose ids follow the current visible display order.
    pub fn click_model(&self) -> ClickModel {
        ClickModel::new(self.visible().into_iter().map(FileEntry::id))
    }

    /// Finds an entry in the full listing by path, regardless of active filters.
    pub fn entry_at(&self, path: &Path) -> Option<&FileEntry> {
        self.entries.iter().find(|e| e.path == path)
    }
}

fn mime_of(e: &FileEntry) -> &str {
    e.mime.as_deref().unwrap_or("application/octet-stream")
}

fn dir_rank(e: &FileEntry) -> u8 {
    match e.kind {
        EntryKind::Directory => 0,
        _ => 1,
    }
}

/// Compares names naturally: digit runs by saturating numeric value and other text case-insensitively.
///
/// Leading-zero run length and then raw bytes break ties, so distinct names never compare equal.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut left, mut right) = (a, b);
    // Retain the first equal-value digit-run length difference as a leading-zero tiebreak.
    let mut zero_tiebreak = Ordering::Equal;

    while let (Some(&ac), Some(&bc)) = (left.as_bytes().first(), right.as_bytes().first()) {
        let ordering = if ac.is_ascii_digit() && bc.is_ascii_digit() {
            let (an, alen) = take_number(left.as_bytes());
            let (bn, blen) = take_number(right.as_bytes());
            left = left.get(alen..).unwrap_or_default();
            right = right.get(blen..).unwrap_or_default();
            let ordering = an.cmp(&bn);
            if ordering == Ordering::Equal && zero_tiebreak == Ordering::Equal {
                zero_tiebreak = alen.cmp(&blen);
            }
            ordering
        } else if ac.is_ascii() && bc.is_ascii() {
            left = left.get(1..).unwrap_or_default();
            right = right.get(1..).unwrap_or_default();
            ac.to_ascii_lowercase().cmp(&bc.to_ascii_lowercase())
        } else {
            let mut achars = left.chars();
            let mut bchars = right.chars();
            let (Some(ac), Some(bc)) = (achars.next(), bchars.next()) else {
                break;
            };
            left = achars.as_str();
            right = bchars.as_str();
            ac.to_lowercase().next().cmp(&bc.to_lowercase().next())
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }

    left.len()
        .cmp(&right.len())
        .then(zero_tiebreak)
        .then_with(|| a.cmp(b))
}

fn take_number(bytes: &[u8]) -> (u128, usize) {
    let len = bytes
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    let digits = &bytes[..len];

    if len <= 19 {
        let value = digits
            .iter()
            .fold(0_u64, |value, &byte| value * 10 + u64::from(byte - b'0'));
        (u128::from(value), len)
    } else {
        let value = digits.iter().fold(0_u128, |value, &byte| {
            value
                .saturating_mul(10)
                .saturating_add(u128::from(byte - b'0'))
        });
        (value, len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queries_matching_every_entry_share_the_sorted_order() {
        let mut model = FileBrowserModel::new();
        model.set_classified_entries(vec![
            FileEntry::directory("Photo B", "Photo B"),
            FileEntry::directory("Photo A", "Photo A"),
        ]);
        assert_eq!(model.visible_order(), &[1, 0]);
        let order = std::sync::Arc::clone(model.queryless.get().expect("sorted listing"));
        for query in ["ph", "photo"] {
            model.set_query(query);
            assert!(std::ptr::eq(model.visible_order(), order.as_ref()));
        }
    }
}
