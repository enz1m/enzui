//! The shape adaptive glass fills: a signed distance field with each
//! connected component's centre and width.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};

/// The longest side an SVG silhouette is rasterised to.
const RASTER: u32 = 1024;

/// A shape for [`enz_adaptive_glass`](super::enz_adaptive_glass): glyphs, a
/// pill, any outline.
///
/// Every connected component (each numeral of a clock, say) becomes its own
/// lens, bending the backdrop towards its own centre. Holes, such as a
/// digit's counters, stay clear. Build it once and share it; the GPU copy is
/// uploaded on first use.
#[derive(Debug)]
pub struct GlassSilhouette {
    pub(super) id: u64,
    pub(super) width: u32,
    pub(super) height: u32,
    /// Per texel: signed distance in texels, component centre x and y, and
    /// component width, as little-endian `f32`s.
    pub(super) texels: Vec<u8>,
    /// The widest component's share of the whole width.
    pub(super) widest: f32,
    /// Coverage, for the plain fallback where glass cannot render.
    alpha: Vec<u8>,
    /// The inked image last built, and its ink.
    inked: std::sync::Mutex<Option<([u8; 4], iced::advanced::image::Handle)>>,
    /// Clear glass for software drawing, once built.
    clear: std::sync::OnceLock<iced::advanced::image::Handle>,
    /// The fallback image last built, and the colour it was built in.
    fallback: std::sync::Mutex<Option<([u8; 4], iced::advanced::image::Handle)>>,
}

/// Why an SVG document could not become a [`GlassSilhouette`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SilhouetteError(String);

impl std::fmt::Display for SilhouetteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "silhouette: {}", self.0)
    }
}

impl std::error::Error for SilhouetteError {}

impl GlassSilhouette {
    /// The shape painted by an SVG `document` whose view box is `width` by
    /// `height`. Fill colour does not matter; coverage does.
    ///
    /// # Errors
    ///
    /// When the document does not parse or has no area.
    pub fn from_svg(document: &str, width: f32, height: f32) -> Result<Self, SilhouetteError> {
        if !(width > 0.0 && height > 0.0) {
            return Err(SilhouetteError("empty view box".into()));
        }
        let tree = resvg::usvg::Tree::from_str(document, &resvg::usvg::Options::default())
            .map_err(|error| SilhouetteError(error.to_string()))?;
        let (raster_width, raster_height) = if height > width {
            let w = ((RASTER as f32 * width / height) as u32).clamp(32, RASTER / 2);
            (w, (w as f32 * height / width).ceil() as u32)
        } else {
            (
                RASTER,
                (RASTER as f32 * height / width).ceil().max(1.0) as u32,
            )
        };
        let mut pixels = resvg::tiny_skia::Pixmap::new(raster_width, raster_height)
            .ok_or_else(|| SilhouetteError("raster too large".into()))?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(
                raster_width as f32 / width,
                raster_height as f32 / height,
            ),
            &mut pixels.as_mut(),
        );
        let alpha: Vec<u8> = pixels.pixels().iter().map(|p| p.alpha()).collect();
        Ok(Self::from_alpha(raster_width, raster_height, &alpha))
    }

    /// The shape covered by an 8-bit `alpha` raster of `width` by `height`.
    ///
    /// # Panics
    ///
    /// When `alpha` does not hold `width * height` values.
    #[must_use]
    pub fn from_alpha(width: u32, height: u32, alpha: &[u8]) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let (w, h) = (width as usize, height as usize);
        assert_eq!(alpha.len(), w * h, "alpha must cover width x height");
        let inside: Vec<bool> = alpha.iter().map(|a| *a >= 128).collect();
        // The distance to the outline, which runs somewhere within the nearest
        // texel across it. A neighbour's nearest can turn out closer.
        let across = |i: usize, sites: &[(f32, u32)]| {
            let (x, y) = (i % w, i / w);
            [
                Some(i),
                (x > 0).then(|| i - 1),
                (x + 1 < w).then_some(i + 1),
                i.checked_sub(w),
                (y + 1 < h).then_some(i + w),
            ]
            .into_iter()
            .flatten()
            .map(|j| {
                let site = sites[j].1 as usize;
                let reach = (x.abs_diff(site % w) as f32).hypot(y.abs_diff(site / w) as f32);
                reach - (f32::from(alpha[site]) / 255.0 - 0.5).abs()
            })
            .fold(f32::MAX, f32::min)
        };
        let inner = distances(w, h, &inside, false);
        let outer = distances(w, h, &inside, true);
        let (labels, centres) = components(w, h, alpha);
        let texels = alpha
            .iter()
            .enumerate()
            .flat_map(|(i, a)| {
                // Partial coverage places the edge within the texel itself.
                let signed = if *a > 0 && *a < 255 {
                    0.5 - f32::from(*a) / 255.0
                } else if inside[i] {
                    -across(i, &inner)
                } else {
                    across(i, &outer)
                };
                let [x, y, component_width] = centres[labels[i]];
                [signed, x, y, component_width]
                    .into_iter()
                    .flat_map(f32::to_le_bytes)
            })
            .collect();
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            texels,
            widest: centres.iter().fold(0.0, |most: f32, c| most.max(c[2])) / width as f32,
            alpha: alpha.to_vec(),
            inked: std::sync::Mutex::default(),
            clear: std::sync::OnceLock::new(),
            fallback: std::sync::Mutex::default(),
        }
    }

    /// The shape filled with `color`, built once per colour.
    pub(super) fn fallback_image(&self, color: iced::Color) -> iced::advanced::image::Handle {
        let rgba8 = color.into_rgba8();
        let mut cache = self
            .fallback
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((known, handle)) = &*cache
            && *known == rgba8
        {
            return handle.clone();
        }
        let [r, g, b, a] = rgba8;
        let pixels: Vec<u8> = self
            .alpha
            .iter()
            .flat_map(|coverage| [r, g, b, ((u16::from(*coverage) * u16::from(a)) / 255) as u8])
            .collect();
        let handle = iced::advanced::image::Handle::from_rgba(self.width, self.height, pixels);
        *cache = Some((rgba8, handle.clone()));
        handle
    }

    /// The shape as inked glass for a renderer without backdrop sampling: the
    /// shader's body strength from top to bottom, as coverage.
    pub(super) fn inked_image(&self, ink: iced::Color) -> iced::advanced::image::Handle {
        let rgba8 = ink.into_rgba8();
        let mut cache = self
            .inked
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((known, handle)) = &*cache
            && *known == rgba8
        {
            return handle.clone();
        }
        let [r, g, b, _] = rgba8;
        let last = self.height.max(2) as f32 - 1.0;
        let pixels: Vec<u8> = self
            .alpha
            .chunks_exact(self.width as usize)
            .enumerate()
            .flat_map(|(row, line)| {
                let strength = 0.94 - 0.14 * row as f32 / last;
                line.iter()
                    .flat_map(move |a| [r, g, b, (f32::from(*a) * strength) as u8])
            })
            .collect();
        let handle = iced::advanced::image::Handle::from_rgba(self.width, self.height, pixels);
        *cache = Some((rgba8, handle.clone()));
        handle
    }

    /// The signed distance at a texel, which may lie outside the raster.
    fn signed(&self, x: i32, y: i32) -> f32 {
        let (cx, cy) = (
            x.clamp(0, self.width as i32 - 1),
            y.clamp(0, self.height as i32 - 1),
        );
        let at = (cy as usize * self.width as usize + cx as usize) * 16;
        let own = f32::from_le_bytes(self.texels[at..at + 4].try_into().expect("four bytes"));
        own + ((x - cx) as f32).hypot((y - cy) as f32)
    }

    /// Clear glass where nothing can bend the backdrop: a light body, lit and
    /// shaded edges and a soft shadow, `margin` texels wider than the shape on
    /// every side.
    pub(super) fn clear_image(&self, margin: u32) -> iced::advanced::image::Handle {
        self.clear
            .get_or_init(|| {
                let unit = self.width as f32 / 1240.0;
                let (width, height) = (self.width + 2 * margin, self.height + 2 * margin);
                let mut pixels = Vec::with_capacity((width * height * 4) as usize);
                for y in -(margin as i32)..(self.height + margin) as i32 {
                    let foot = (y as f32 / self.height as f32).clamp(0.0, 1.0);
                    for x in -(margin as i32)..(self.width + margin) as i32 {
                        let signed = self.signed(x, y);
                        let coverage = (0.5 - signed).clamp(0.0, 1.0);
                        let out = signed.max(0.0) / unit;
                        let below = self.signed(x, y - (7.0 * unit) as i32).max(0.0) / unit;
                        let fade = (1.0 - out / (margin as f32 / unit)).clamp(0.0, 1.0);
                        let thrown =
                            (0.22 * (-below / 14.0).exp() + 0.12 * (-out / 3.0).exp()) * fade;
                        if coverage <= 0.0 {
                            pixels.extend([14, 18, 30, (thrown * 255.0) as u8]);
                            continue;
                        }
                        let slope = [
                            self.signed(x + 2, y) - self.signed(x - 2, y),
                            self.signed(x, y + 2) - self.signed(x, y - 2),
                        ];
                        let facing = (slope[0] * -0.50 + slope[1] * -0.866)
                            / slope[0].hypot(slope[1]).max(0.001);
                        let (near, far) = (facing.max(0.0), (-facing).max(0.0));
                        let depth = (-signed).max(0.0) / unit;
                        let shade = 0.30 * (0.3 + 0.7 * far) * (-depth / 7.0).exp();
                        let lip = (-0.5 * (depth - 1.3).powi(2)).exp() * (0.10 + 0.60 * near);
                        let glow = (-0.5 * ((depth - 13.0) / 5.0).powi(2)).exp() * 0.20 * far;
                        let light = (0.30 - 0.10 * foot + lip + glow).min(1.0);
                        // Light over shade.
                        let alpha = light + shade * (1.0 - light);
                        let tone = light / alpha.max(0.001);
                        let alpha = alpha * coverage + thrown * (1.0 - coverage);
                        let color = [30.0, 38.0, 60.0].map(|c| (c + (255.0 - c) * tone) as u8);
                        pixels.extend([color[0], color[1], color[2], (alpha * 255.0) as u8]);
                    }
                }
                iced::advanced::image::Handle::from_rgba(width, height, pixels)
            })
            .clone()
    }

    /// Width over height.
    #[must_use]
    pub fn aspect_ratio(&self) -> f32 {
        self.width as f32 / self.height as f32
    }
}

/// Labels every texel with a connected component and returns each
/// component's centre and width, in texels.
fn components(width: usize, height: usize, alpha: &[u8]) -> (Vec<usize>, Vec<[f32; 3]>) {
    let mut labels = vec![usize::MAX; alpha.len()];
    let mut centres = Vec::new();
    let mut queue = VecDeque::new();
    let neighbours = |i: usize| {
        [
            i.checked_sub(width),
            (i + width < alpha.len()).then_some(i + width),
            (!i.is_multiple_of(width)).then(|| i - 1),
            (i % width + 1 < width).then_some(i + 1),
        ]
    };
    for seed in 0..alpha.len() {
        if alpha[seed] == 0 || labels[seed] != usize::MAX {
            continue;
        }
        let id = centres.len();
        let (mut left, mut right, mut top, mut bottom) =
            (seed % width, seed % width, seed / width, seed / width);
        labels[seed] = id;
        queue.push_back(seed);
        while let Some(i) = queue.pop_front() {
            left = left.min(i % width);
            right = right.max(i % width);
            top = top.min(i / width);
            bottom = bottom.max(i / width);
            for j in neighbours(i).into_iter().flatten() {
                if alpha[j] > 0 && labels[j] == usize::MAX {
                    labels[j] = id;
                    queue.push_back(j);
                }
            }
        }
        centres.push([
            (left + right + 1) as f32 * 0.5,
            (top + bottom + 1) as f32 * 0.5,
            (right - left + 1) as f32,
        ]);
    }
    if centres.is_empty() {
        centres.push([width as f32 * 0.5, height as f32 * 0.5, width as f32]);
        labels.fill(0);
    }
    // Texels outside every shape take their nearest component, so sampling
    // across an edge or a counter never mixes a centre with nothing.
    queue.extend(
        labels
            .iter()
            .enumerate()
            .filter_map(|(i, id)| (*id != usize::MAX).then_some(i)),
    );
    while let Some(i) = queue.pop_front() {
        for j in neighbours(i).into_iter().flatten() {
            if labels[j] == usize::MAX {
                labels[j] = labels[i];
                queue.push_back(j);
            }
        }
    }
    (labels, centres)
}

/// Euclidean distance from every texel to the nearest texel whose `inside`
/// equals `seed`, and that texel (Felzenszwalb and Huttenlocher's two-pass
/// transform).
fn distances(width: usize, height: usize, inside: &[bool], seed: bool) -> Vec<(f32, u32)> {
    let mut values: Vec<(f32, u32)> = (0..)
        .zip(inside)
        .map(|(i, v)| (if *v == seed { 0.0 } else { 1e6 }, i))
        .collect();
    let n = width.max(height);
    let mut input = vec![(0.0, 0); n];
    let mut output = vec![(0.0, 0); n];
    let mut sites = vec![0usize; n];
    let mut cuts = vec![0.0; n + 1];
    for line in values.chunks_exact_mut(width) {
        input[..width].copy_from_slice(line);
        distance_line(&input[..width], line, &mut sites, &mut cuts);
    }
    for x in 0..width {
        for y in 0..height {
            input[y] = values[y * width + x];
        }
        distance_line(
            &input[..height],
            &mut output[..height],
            &mut sites,
            &mut cuts,
        );
        for y in 0..height {
            values[y * width + x] = (output[y].0.sqrt(), output[y].1);
        }
    }
    values
}

/// One-dimensional squared distance transform along a line.
fn distance_line(
    input: &[(f32, u32)],
    output: &mut [(f32, u32)],
    sites: &mut [usize],
    cuts: &mut [f32],
) {
    let mut k = 0;
    sites[0] = 0;
    cuts[0] = f32::NEG_INFINITY;
    cuts[1] = f32::INFINITY;
    for q in 1..input.len() {
        let mut s;
        loop {
            let p = sites[k];
            s = ((input[q].0 + (q * q) as f32) - (input[p].0 + (p * p) as f32))
                / (2.0 * (q as f32 - p as f32));
            if s > cuts[k] {
                break;
            }
            k -= 1;
        }
        k += 1;
        sites[k] = q;
        cuts[k] = s;
        cuts[k + 1] = f32::INFINITY;
    }
    k = 0;
    for (q, value) in output.iter_mut().enumerate() {
        while cuts[k + 1] < q as f32 {
            k += 1;
        }
        let offset = q as f32 - sites[k] as f32;
        let (reach, near) = input[sites[k]];
        *value = (offset * offset + reach, near);
    }
}

#[cfg(test)]
mod tests {
    use super::GlassSilhouette;

    #[test]
    fn distances_follow_a_slanted_edge_between_texels() {
        // Covered to the right of x = 20 + y / 8.
        let (width, height) = (64_u32, 64_u32);
        let edge = |y: f32| 20.0 + y / 8.0;
        let alpha: Vec<u8> = (0..width * height)
            .map(|i| {
                let (x, y) = ((i % width) as f32, (i / width) as f32 + 0.5);
                ((x + 1.0 - edge(y)).clamp(0.0, 1.0) * 255.0).round() as u8
            })
            .collect();
        let shape = GlassSilhouette::from_alpha(width, height, &alpha);
        let slope = 1.0_f32.hypot(1.0 / 8.0);
        let mut error = 0.0;
        for y in 16..48 {
            for x in 4..60 {
                let exact = (edge(y as f32 + 0.5) - (x as f32 + 0.5)) / slope;
                error += (shape.signed(x, y) - exact).abs() / (32.0 * 56.0);
            }
        }
        // Measured to whole texels it is 0.27.
        assert!(error < 0.12, "off by {error} on average");
    }
}
