//! Adaptive liquid glass in any shape: numerals, a pill, an outline.
//!
//! [`enz_adaptive_glass`] fills a [`GlassSilhouette`] with a flat glass lens
//! over whatever the window drew behind it. Each connected component of the
//! shape (each numeral of a clock) bends the backdrop towards its own centre,
//! with colour separating at the rim, a soft contour highlight, and a tone
//! that adapts to the backdrop: over dark content the glass lifts towards
//! white to stay legible, over bright content it stays translucent. One tone
//! covers the whole shape, so separate components never band.
//!
//! Two presets, [`AdaptiveGlass::Clear`] (sharp) and
//! [`AdaptiveGlass::Frosted`] (diffused), follow the approved login-clock
//! recipe; [`AdaptiveGlass::material`] returns it for a given width so a
//! custom primitive can reuse it.
//!
//! Shapes that must read as text take an ink with [`EnzAdaptiveGlass::ink`]:
//! light or deep glass that keeps a contrast floor against the backdrop at
//! every pixel. Without one there is no floor.
//!
//! Large shapes that may be looked at before they are read take
//! [`EnzAdaptiveGlass::clear`]: liquid glass that swirls the sharp picture and
//! has no fill. Its light, edges and shadow follow the picture around each
//! part of the shape. Glass can move between the two.
//!
//! Reduced motion removes refraction and dispersion. Reduced transparency
//! and high contrast use a solid fill. When transparency is allowed, the
//! software renderer approximates inked and clear glass with translucent
//! pictures.
//!
//! ```no_run
//! use std::sync::Arc;
//! use enzui_widgets::adaptive_glass::{AdaptiveGlass, GlassSilhouette, enz_adaptive_glass};
//!
//! let pill = Arc::new(
//!     GlassSilhouette::from_svg(
//!         "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 360 128'>\
//!          <rect width='360' height='128' rx='64'/></svg>",
//!         360.0,
//!         128.0,
//!     )
//!     .expect("a valid document"),
//! );
//! let view: iced::Element<'_, ()> = enz_adaptive_glass(pill, AdaptiveGlass::Clear)
//!     .width(360)
//!     .into();
//! ```

mod primitive;
mod silhouette;

use std::sync::Arc;

use enzui_theme::{MaterialPolicy, MaterialStyle};
use iced::advanced::image::{self, Renderer as _};
use iced::advanced::material::Material;
use iced::advanced::widget::Tree;
use iced::advanced::{Layout, Renderer as _, Widget, layout, mouse, renderer};
use iced::{Color, Element, Length, Rectangle, Size};
use iced_wgpu::primitive::Renderer as _;

pub use silhouette::{GlassSilhouette, SilhouetteError};

use primitive::GlassPrimitive;

/// The room clear glass keeps for its shadow, as a share of its width.
const SHADOW: f32 = 0.045;

/// The two adaptive glass recipes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdaptiveGlass {
    /// Sharp: the backdrop shows through unblurred.
    Clear,
    /// Diffused: the backdrop is blurred behind the lens.
    Frosted,
}

impl AdaptiveGlass {
    /// The material for a shape `width` logical pixels wide, settled by
    /// `policy`.
    ///
    /// Bevel width and optical depth carry half lengths, scaled in the shader
    /// by each component's share of the whole width; dispersion is likewise
    /// relative. Per 375 px component that is a 29 px rim reach, a 47 px
    /// displacement and 9.1 px of colour separation.
    #[must_use]
    pub fn material(self, width: f32, policy: &MaterialPolicy) -> Material {
        let frosted = self == Self::Frosted;
        let mut tokens = if frosted {
            MaterialStyle::Frosted
        } else {
            MaterialStyle::Clear
        }
        .tokens();
        tokens.contrast_protection = 0.0;
        tokens.brightness = 0.0;
        tokens.tint_opacity = 0.003;
        tokens.bevel_width = (width * 29.0 / 750.0).clamp(0.25, 96.0);
        tokens.optical_depth = (width * 47.0 / 750.0).clamp(0.25, 96.0);
        tokens.refraction = 1.0;
        tokens.dispersion = (width * 9.1 / 750.0 / 36.0).clamp(0.0, 1.0);
        tokens.index_of_refraction = 1.5;
        tokens.saturation = 1.0;
        tokens.color_diffusion = 0.0;
        tokens.color_reach = 24.0;
        tokens.light_angle = 250.0;
        tokens.profile_curvature = 2.0;
        tokens.highlight = if frosted { 0.16 } else { 0.18 };
        tokens.blur_sigma = if frosted { 3.5 } else { 0.0 };
        policy.settle(tokens).to_material([0.0; 4], Color::WHITE)
    }
}

/// Fills `silhouette` with adaptive glass of the `preset` recipe.
#[must_use]
pub fn enz_adaptive_glass(
    silhouette: Arc<GlassSilhouette>,
    preset: AdaptiveGlass,
) -> EnzAdaptiveGlass {
    EnzAdaptiveGlass {
        silhouette,
        preset,
        width: Length::Fill,
        alpha: 1.0,
        fallback: None,
        ink: None,
        clear: 0.0,
    }
}

/// A shape of adaptive glass; see the [module docs](self).
///
/// Its height follows the silhouette's aspect ratio. It publishes no
/// semantics: wrap it in a labelled container when it carries meaning, as a
/// clock does.
pub struct EnzAdaptiveGlass {
    silhouette: Arc<GlassSilhouette>,
    preset: AdaptiveGlass,
    width: Length,
    alpha: f32,
    fallback: Option<Color>,
    ink: Option<Color>,
    clear: f32,
}

impl EnzAdaptiveGlass {
    /// Fill the shape with glass of this `ink`: light glass over dark
    /// backdrops, deep glass over bright ones. The picture still shows and
    /// bends inside, but every pixel keeps about 3:1 against the backdrop
    /// behind it, so numerals read over any picture.
    #[must_use]
    pub fn ink(mut self, ink: Color) -> Self {
        self.ink = Some(ink);
        self
    }

    /// How much of the glass is clear liquid, `0..=1`: 1 bends the sharp
    /// picture with no ink in it, 0 is the glass described by the other
    /// settings, and values between blend the two for a transition.
    #[must_use]
    pub fn clear(mut self, clear: f32) -> Self {
        self.clear = clear.clamp(0.0, 1.0);
        self
    }

    /// The width; fills by default.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Overall opacity, for fading the shape in or out.
    #[must_use]
    pub fn alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha.clamp(0.0, 1.0);
        self
    }

    /// The plain fill used where glass cannot render; the theme's text colour
    /// by default.
    #[must_use]
    pub fn fallback_color(mut self, color: Color) -> Self {
        self.fallback = Some(color);
        self
    }
}

impl<Message> Widget<Message, iced::Theme, iced::Renderer> for EnzAdaptiveGlass {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &iced::Renderer, limits: &layout::Limits) {
        let width = limits.resolve(self.width, Length::Shrink, Size::ZERO).width;
        let height = width / self.silhouette.aspect_ratio();
        layout::Node::new(limits.resolve(self.width, height, Size::new(width, height))).apply(tree);
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if bounds.width < 1.0 || bounds.height < 1.0 || self.alpha <= 0.0 {
            return;
        }
        let policy = crate::theme_lookup::material_policy(theme);
        if renderer.supports_primitives()
            && renderer.material_support().is_optical()
            && !policy.forbids_material()
        {
            let mut material = self.preset.material(bounds.width, &policy);
            if self.clear >= 1.0 {
                material.blur_sigma = 0.0;
            } else if self.ink.is_some() {
                // Fine backdrop detail would compete with the shape's own edge.
                material.blur_sigma = match self.preset {
                    AdaptiveGlass::Clear => 2.0,
                    AdaptiveGlass::Frosted => 11.0,
                };
            }
            // A measure-only boundary makes the frame behind a sampleable
            // scene without painting a panel; the primitive does the optics.
            let margin = if self.clear > 0.0 {
                bounds.width * SHADOW
            } else {
                0.0
            };
            let painted = bounds.expand(margin);
            let mut boundary = material;
            boundary.measure_only = true;
            boundary.blur_sigma = 0.0;
            boundary.refraction = 0.0;
            renderer.with_layer_material(painted, boundary, |renderer| {
                renderer.draw_primitive(
                    painted,
                    GlassPrimitive {
                        ink: self.ink,
                        silhouette: Arc::clone(&self.silhouette),
                        material,
                        alpha: self.alpha,
                        clear: self.clear,
                        margin,
                        key: GlassPrimitive::key_for(
                            &self.silhouette,
                            bounds,
                            &material,
                            self.alpha,
                            self.ink,
                            self.clear,
                        ),
                    },
                );
            });
            return;
        }
        let color = self
            .fallback
            .or(self.ink)
            .unwrap_or_else(|| crate::theme_lookup::palette(theme).text);
        let handle = || match self.ink {
            Some(ink) if !policy.forbids_material() => self.silhouette.inked_image(ink),
            _ => self.silhouette.fallback_image(color),
        };
        let clear = if policy.forbids_material() {
            0.0
        } else {
            self.clear
        };
        let margin = (self.silhouette.width as f32 * SHADOW).ceil();
        let around = bounds.expand(margin * bounds.width / self.silhouette.width as f32);
        for (handle, bounds, opacity) in [
            (clear < 1.0).then(|| (handle(), bounds, 1.0 - clear)),
            (clear > 0.0).then(|| (self.silhouette.clear_image(margin as u32), around, clear)),
        ]
        .into_iter()
        .flatten()
        {
            renderer.draw_image(
                image::Image {
                    opacity: self.alpha * opacity,
                    ..image::Image::new(handle)
                },
                bounds,
                bounds,
            );
        }
    }
}

impl<'a, Message: 'a> From<EnzAdaptiveGlass> for Element<'a, Message> {
    fn from(glass: EnzAdaptiveGlass) -> Self {
        Element::new(glass)
    }
}
