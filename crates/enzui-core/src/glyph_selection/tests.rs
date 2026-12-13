use super::*;

/// Two lines of 10 px glyphs, 12 px tall, 20 px apart.
fn page() -> GlyphText {
    let mut glyphs = Vec::new();
    for (line, words) in ["The quick fox", "jumps over"].iter().enumerate() {
        for (i, ch) in words.chars().enumerate() {
            glyphs.push(Glyph::new(
                ch,
                [i as f32 * 10.0, line as f32 * 20.0, 10.0, 12.0],
                line as u32,
            ));
        }
    }
    GlyphText::new(glyphs)
}
