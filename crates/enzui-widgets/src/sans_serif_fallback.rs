//! Select an installed proportional sans-serif fallback for the process font system.
//!
//! Preferred families must own an upright, non-monospaced face. Candidates are
//! shaped at Normal and Bold using a Latin probe, favoring those whose glyphs avoid
//! monospace and emoji-family faces. Proportional fallback to another family is
//! allowed. This checks two weights and one probe string, not universal glyph or
//! weight coverage. If every shaping check fails, the first structurally suitable
//! candidate remains the best-effort choice.
//!
//! [`ensure_sans_serif_fallback`] prefers the interface font, so plain iced text
//! matches framework text, and installs again when that font changes.
//! Installation is disabled on macOS and Windows. A product renderer’s font feature
//! graph may differ from the headless test graph, so headless success alone does
//! not prove deployed font selection. [`sans_serif_resolves`] checks font-database
//! resolution, which can succeed even when actual shaping substitutes another face.

use iced::advanced::graphics::text::cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight, fontdb,
};

/// Preferred installed family names, in selection order.
///
/// Candidates must own an upright proportional face and are favored when the
/// Normal/Bold shaping probe remains proportional. Other installed families follow
/// in lexicographic order. Names are matched case-insensitively.
///
/// Mobile: Adwaita Sans first, enzimOS Mobile's UI font. The phone's Linux system has none of the
/// others, but a Flatpak runtime brings DejaVu Sans, so the apps in a sandbox drew in another font
/// than the shell (the host's fonts are there too, Flatpak shares them).
pub const SANS_SERIF_PREFERENCES: &[&str] = &[
    "Adwaita Sans",
    "Fira Sans",
    "Open Sans",
    "DejaVu Sans",
    "Liberation Sans",
    "Noto Sans",
    "Cantarell",
    "Nimbus Sans",
    "FreeSans",
];

fn family_has_upright_proportional_face(db: &fontdb::Database, family: &str) -> bool {
    db.faces().any(|face| {
        !face.monospaced
            && face.style == fontdb::Style::Normal
            && face
                .families
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(family))
    })
}

fn cosmic_weight(weight: iced::font::Weight) -> u16 {
    use iced::font::Weight as W;
    match weight {
        W::Thin => 100,
        W::ExtraLight => 200,
        W::Light => 300,
        W::Normal => 400,
        W::Medium => 500,
        W::Semibold => 600,
        W::Bold => 700,
        W::ExtraBold => 800,
        W::Black => 900,
    }
}

const SPAN_PROBE_TEXT: &str = "Settings hjiWQ";

fn family_renders_span_proportionally(system: &mut FontSystem, family: &str) -> bool {
    // Query matching alone cannot expose the shaper’s cross-family substitutions.
    for anchor in [iced::font::Weight::Normal, iced::font::Weight::Bold] {
        let mut buffer = Buffer::new(system, Metrics::new(13.0, 16.0));
        buffer.set_text(
            SPAN_PROBE_TEXT,
            &Attrs::new()
                .family(Family::Name(family))
                .weight(Weight(cosmic_weight(anchor))),
            Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(system, false);

        let mut shaped_any = false;
        for glyph in buffer.layout_runs().flat_map(|run| run.glyphs.iter()) {
            shaped_any = true;
            let Some(face) = system.db().face(glyph.font_id) else {
                return false;
            };
            if face.monospaced {
                return false;
            }
            if face
                .families
                .iter()
                .any(|(name, _)| name.to_ascii_lowercase().contains("emoji"))
            {
                return false;
            }
        }
        if !shaped_any {
            return false;
        }
    }
    true
}

fn canonical_family_name(db: &fontdb::Database, family: &str) -> Option<String> {
    db.faces().find_map(|face| {
        face.families
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(family))
            .map(|(name, _)| name.clone())
    })
}

/// Choose a fallback against the supplied font database without mutating it.
///
/// Installed preferences precede other upright proportional families in lexicographic
/// order. A cloned database is used to shape a Latin probe at Normal and Bold; the
/// first candidate avoiding monospace and emoji-family glyphs wins. Other proportional
/// families may supply glyphs. If every probe fails, return the first structurally
/// suitable candidate; return `None` only when no candidate exists.
///
/// Each call constructs a probe font system and can shape multiple candidates.
pub fn resolve_sans_serif_family(db: &fontdb::Database) -> Option<String> {
    let mut probe = FontSystem::new_with_locale_and_db("en-US".to_owned(), db.clone());
    let mut seen = std::collections::HashSet::new();
    let mut first = None;

    for pref in SANS_SERIF_PREFERENCES {
        if let Some(name) = canonical_family_name(db, pref)
            .filter(|_| family_has_upright_proportional_face(db, pref))
            && seen.insert(name.to_ascii_lowercase())
        {
            first.get_or_insert_with(|| name.clone());
            if family_renders_span_proportionally(&mut probe, &name) {
                return Some(name);
            }
        }
    }

    let lex: std::collections::BTreeSet<&str> = db
        .faces()
        .filter(|face| !face.monospaced && face.style == fontdb::Style::Normal)
        .filter_map(|face| face.families.first().map(|(name, _)| name.as_str()))
        .collect();
    for name in lex {
        if seen.insert(name.to_ascii_lowercase()) {
            first.get_or_insert_with(|| name.to_owned());
            if family_renders_span_proportionally(&mut probe, name) {
                return Some(name.to_owned());
            }
        }
    }
    first
}

/// Check whether the process sans-serif generic resolves at weights 400, 500, 600 and 700.
///
/// This queries the font database, not rendered glyphs. A positive result does not
/// guarantee that shaping stays proportional or that every glyph paints.
///
/// # Panics
///
/// Panics if the process font-system lock is poisoned.
pub fn sans_serif_resolves() -> bool {
    use iced::advanced::graphics::text::font_system;

    let mut system = font_system().write().expect("font system poisoned");
    let db = system.raw().db();
    [400u16, 500, 600, 700].iter().all(|w| {
        db.query(&fontdb::Query {
            families: &[fontdb::Family::SansSerif],
            weight: fontdb::Weight(*w),
            style: fontdb::Style::Normal,
            ..Default::default()
        })
        .is_some()
    })
}

/// Point the process sans-serif generic at the interface font and return its name.
///
/// Text drawn with `Font::DEFAULT` then matches the text enzUI draws. When the
/// theme names no family, or one that is not installed, the family comes from
/// [`resolve_sans_serif_family`]. Returns `None` without mutation on macOS and
/// Windows, or when no upright proportional candidate exists.
/// Use [`ensure_sans_serif_fallback`] to install only when the interface font changed.
///
/// # Panics
///
/// On platforms that install, panics if the process font-system lock is poisoned.
pub fn install_sans_serif_fallback() -> Option<String> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        None
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        use enzui_theme::{FontFamily, FontRole, text_defaults};
        use iced::advanced::graphics::text::font_system;

        let mut system = font_system().write().expect("font system poisoned");
        let db = system.raw().db();
        let interface = match text_defaults::published_family(FontRole::Ui) {
            FontFamily::Named(name) => canonical_family_name(db, &name)
                .filter(|name| family_has_upright_proportional_face(db, name)),
            FontFamily::Generic(_) => None,
        };
        let chosen = interface.or_else(|| resolve_sans_serif_family(db))?;
        system.set_sans_serif_family(&chosen);
        Some(chosen)
    }
}

static SEAM_REACHED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Return the process-wide number of fallback-seam calls, including calls after installation.
///
/// This diagnostic tally has no ordering relation to other state. Concurrent callers
/// can contribute to a delta measured around a particular widget construction.
pub fn seam_reached_count() -> u64 {
    SEAM_REACHED.load(std::sync::atomic::Ordering::Relaxed)
}

/// Install the sans-serif family on first use and again whenever the published
/// text defaults change, and count every seam call.
///
/// Framework text constructors call this automatically. Other calls only
/// increment the diagnostic tally and compare a counter.
///
/// # Panics
///
/// Propagates an installation panic, including a poisoned font-system lock.
/// Later calls panic too, because the install lock is then poisoned.
pub fn ensure_sans_serif_fallback() {
    use std::sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    };

    // Count every call so diagnostics can observe each construction seam.
    SEAM_REACHED.fetch_add(1, Ordering::Relaxed);

    static INSTALLED: AtomicU64 = AtomicU64::new(u64::MAX);
    static INSTALLING: Mutex<()> = Mutex::new(());
    let generation = enzui_theme::text_defaults::generation();
    if INSTALLED.load(Ordering::Acquire) == generation {
        return;
    }
    let _installing = INSTALLING.lock().expect("sans-serif install poisoned");
    if INSTALLED.load(Ordering::Acquire) != generation {
        let _ = install_sans_serif_fallback();
        INSTALLED.store(generation, Ordering::Release);
    }
}
