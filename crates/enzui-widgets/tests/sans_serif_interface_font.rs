//! Plain iced text and framework text share the interface font. The font system
//! and the published defaults are process-wide, so this runs in its own binary.

use enzui_theme::{EnzTheme, FontFamily, FontRole, text_defaults};
use enzui_widgets::sans_serif_fallback::ensure_sans_serif_fallback;
use iced::advanced::graphics::text::{cosmic_text::Family, font_system};

fn sans_serif_after(family: &str) -> String {
    let mut theme = EnzTheme::light();
    theme
        .font_catalog
        .set_family(FontRole::Ui, FontFamily::Named(family.to_owned()));
    text_defaults::publish(&theme);
    ensure_sans_serif_fallback();
    let mut system = font_system().write().expect("font system");
    system.raw().db().family_name(&Family::SansSerif).to_owned()
}

#[test]
fn generic_sans_serif_follows_an_installed_interface_font() {
    font_system()
        .write()
        .expect("font system")
        .load_font(include_bytes!("badge_alignment_font.ttf").as_slice().into())
        .expect("fixture font");

    let _ = sans_serif_after("No Such Interface Font");
    assert_eq!(
        sans_serif_after("Enz Badge Alignment"),
        "Enz Badge Alignment"
    );
    assert_ne!(
        sans_serif_after("No Such Interface Font"),
        "No Such Interface Font"
    );
}
