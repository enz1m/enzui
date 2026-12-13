use super::*;

// OkLCh sampling distributes fixed-chroma hues around the circle; an RGB-primary
// grid would cluster samples near the primaries and miss hue drift elsewhere.
fn hue_grid() -> Vec<Color> {
    let mut inks = Vec::new();
    for step in 0..24 {
        let h = step as f32 / 24.0 * std::f32::consts::TAU;
        for &(l, c) in &[(0.55_f32, 0.14_f32), (0.70, 0.10), (0.45, 0.09)] {
            let col = oklab_to_srgb(l, c * h.cos(), c * h.sin());
            if col.r >= 0.0
                && col.r <= 1.0
                && col.g >= 0.0
                && col.g <= 1.0
                && col.b >= 0.0
                && col.b <= 1.0
            {
                inks.push(quantise_srgb(col));
            }
        }
    }
    inks
}
