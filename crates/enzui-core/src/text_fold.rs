//! Matching text the way people search: without case or accents.
//!
//! [`fold`] reduces text to a search key: canonical decomposition, combining
//! marks removed, full lower case (`ß` becomes `ss`, `Σ` becomes `σ`), and
//! compatibility forms (`ﬁ`, full-width letters) unfolded. `cafe` then finds
//! `Café`, `STRASSE` finds `Straße`. [`contains`] tests a folded haystack for
//! a folded needle. The framework's filters (file browser, command palette,
//! font chooser, emoji search) match through it.

use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

/// The search key of `text`; see the module docs.
#[must_use]
pub fn fold(text: &str) -> String {
    // ASCII is its own NFKD form, has no combining marks, and lowercases
    // byte for byte, so the Unicode route would produce exactly this.
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    fold_unicode(text)
}

fn fold_unicode(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.nfkd().filter(|c| !is_combining_mark(*c)) {
        match c {
            'ß' | 'ẞ' => folded.push_str("ss"),
            'ς' => folded.push('σ'),
            c => folded.extend(c.to_lowercase()),
        }
    }
    folded
}

/// Whether `haystack` contains `needle`, both folded.
#[must_use]
pub fn contains(haystack: &str, needle: &str) -> bool {
    fold(haystack).contains(&fold(needle))
}
