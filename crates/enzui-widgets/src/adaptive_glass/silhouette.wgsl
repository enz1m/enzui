// Adaptive glass over an arbitrary silhouette, appended to the renderer's
// material shader (`iced_wgpu::shader::MATERIAL`) for `u`, `filtered` and the
// colour helpers.
//
// The silhouette texture holds, per texel, the signed distance to the outline
// in texels (negative inside) and the centre and width of the connected
// component the texel belongs to. Each component is its own lens:
// its rim folds the backdrop towards the component's centre, its body bends
// gently, and colour separates along the same direction.

struct Silhouette { source_width: f32, alpha: f32, unused: vec2<f32>, ink: vec4<f32> };
@group(0) @binding(5) var silhouette_texture: texture_2d<f32>;
@group(0) @binding(6) var<uniform> silhouette: Silhouette;

fn silhouette_texel(p: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(silhouette_texture)) - vec2<i32>(1);
    return textureLoad(silhouette_texture, clamp(p, vec2<i32>(0), last), 0);
}

// Bilinear by hand: float32 filtering is an optional feature.
fn silhouette_field(p: vec2<f32>) -> vec4<f32> {
    let uv = (p - u.region.xy) / (2.0 * u.region.zw) + vec2<f32>(0.5);
    let texel = uv * vec2<f32>(textureDimensions(silhouette_texture)) - vec2<f32>(0.5);
    let base = vec2<i32>(floor(texel));
    let part = fract(texel);
    return mix(
        mix(silhouette_texel(base), silhouette_texel(base + vec2<i32>(1, 0)), part.x),
        mix(silhouette_texel(base + vec2<i32>(0, 1)), silhouette_texel(base + vec2<i32>(1, 1)), part.x),
        part.y,
    );
}

fn backdrop_luma(p: vec2<f32>) -> f32 {
    return dot(srgb_encode(straight(filtered(p))), vec3<f32>(0.299, 0.587, 0.114));
}

// One tone for the whole region, from a 4 x 3 grid over its inner 85 %, so
// separate shapes never band against each other.
fn ambient_luma() -> f32 {
    var sum = 0.0;
    for (var y = 0; y < 3; y++) {
        for (var x = 0; x < 4; x++) {
            let at = (vec2<f32>(f32(x), f32(y)) + 0.5) / vec2<f32>(4.0, 3.0) * 2.0 - 1.0;
            sum += backdrop_luma(u.region.xy + u.region.zw * at * 0.85);
        }
    }
    return sum / 12.0;
}

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The contrast inked glass keeps against its own backdrop: WCAG's 3:1 for
// large text, with a little to spare for the rim's shading.
const INK_CONTRAST: f32 = 3.6;

// Pale glass over `seen`, the refracted backdrop: a veil of ink, densest at the
// top so that the shape reads as lit from above. It is mixed as encoded values;
// linear light would drown a dark picture in the ink.
fn pale_glass(seen: vec3<f32>, foot: f32, haze: f32, inside: f32) -> vec3<f32> {
    let shown = srgb_encode(seen);
    let grey = dot(shown, vec3<f32>(0.299, 0.587, 0.114));
    let rich = clamp(mix(vec3<f32>(grey), shown, 1.45), vec3<f32>(0.0), vec3<f32>(1.0));
    // The rim is clearer than the body: glass is thinnest there.
    let strength = mix(0.74, 0.50, foot) + haze - 0.16 * exp(-inside * inside / 6.0);
    return srgb_decode(mix(rich, silhouette.ink.rgb, strength));
}

// Deep glass filters the light as tinted glass does, and keeps the ink's hue.
fn deep_glass(seen: vec3<f32>, foot: f32, haze: f32) -> vec3<f32> {
    let ink = srgb_decode(silhouette.ink.rgb);
    let hue = ink / max(luminance(ink), 0.001);
    let tint = mix(vec3<f32>(1.0), hue, 0.55) * 0.25 * mix(0.80, 1.16, foot);
    return seen * tint + ink * haze;
}

// Holds glass of the silhouette's ink to its contrast floor and lights its rim.
// `toward_light` faces the light along the rim, and `fine` narrows the shading
// for small shapes, which it would fill.
fn inked(seen: vec3<f32>, behind: vec3<f32>, foot: f32, inside: f32, toward_light: f32, fine: f32) -> vec3<f32> {
    let light = luminance(srgb_decode(silhouette.ink.rgb)) > 0.35;
    let haze = select(0.0, 0.10, u.optics.w > 4.0 * max(u.surface.z, 0.0001));
    let below = luminance(behind) + 0.05;
    let near = max(toward_light, 0.0);
    let far = max(-toward_light, 0.0);
    let depth = inside / fine;
    if !light {
        var body = deep_glass(seen, foot, haze);
        body *= min(max(below / INK_CONTRAST - 0.05, 0.0) / max(luminance(body), 0.0001), 1.0);
        // The light runs inside the edge: a lip on it would fray a dark shape on pale paper.
        let sheen = exp(-(depth - 5.0) * (depth - 5.0) / 14.0) * (0.13 * near + 0.05 * far);
        let pool = exp(-depth / 16.0) * 0.07 * far;
        return srgb_decode(srgb_encode(body) + vec3<f32>(sheen + pool) * mix(0.6, 1.0, fine));
    }
    var body = pale_glass(seen, foot, haze, inside);
    let floor = min(below * INK_CONTRAST - 0.05, 1.0);
    let own = luminance(body);
    body = mix(body, vec3<f32>(1.0), clamp((floor - own) / max(1.0 - own, 0.001), 0.0, 1.0));
    // A soft lip where the rim faces the light, a fainter one on the far side,
    // and a shade just inside where the edge turns away.
    let lip = exp(-(inside - 1.0) * (inside - 1.0) / 1.4) * mix(0.55, 1.0, fine);
    let gleam = lip * (0.42 * pow(near, 1.5) + 0.14 * far) + exp(-depth / 9.0) * 0.06 * near;
    let turn = exp(-(depth - 5.0) * (depth - 5.0) / 22.0) * 0.10 * fine * far;
    return srgb_decode(srgb_encode(body) * (1.0 - turn) + vec3<f32>(gleam));
}

@fragment
fn fs_silhouette(input: Varying) -> @location(0) vec4<f32> {
    let p = input.position.xy;
    let field = silhouette_field(p);
    let signed = field.r * (u.region.z * 2.0 / silhouette.source_width);
    let coverage = 1.0 - smoothstep(-0.75, 0.75, signed);
    if coverage <= 0.0 {
        return vec4<f32>(0.0);
    }

    let scale = max(u.surface.z, 0.0001);
    let component = field.a / silhouette.source_width;
    let centre = u.region.xy
        + (field.gb / vec2<f32>(textureDimensions(silhouette_texture)) - vec2<f32>(0.5)) * 2.0 * u.region.zw;
    let towards = centre - p;
    let direction = towards / max(length(towards), scale);
    // Smooth tails: no hard line between rim and body.
    let reach = max(2.0 * u.shape.y * component, scale);
    let depth = max(-signed, 0.0) / reach;
    let fold_weight = exp(-4.0 * depth * depth);
    let chroma_weight = exp(-1.5 * depth * depth);
    let strength = 2.0 * u.shape.z * u.optics.x * component;
    let body_bend = towards * (0.045 * u.optics.x);
    let base = p + mix(body_bend, direction * strength, fold_weight);
    let chroma = u.optics.z * CHROMA_PER_DISPERSION * component * scale;
    let half_width = max(u.region.z * component, scale);
    let body_fringe = -towards / half_width * (0.06 * chroma);
    let fringe = mix(body_fringe, -direction * chroma, chroma_weight);
    let sample = filtered(base);
    var color = vec3<f32>(
        straight(filtered(base + fringe)).r,
        straight(sample).g,
        straight(filtered(base - fringe)).b,
    );
    if silhouette.ink.a > 0.0 {
        let step = max(2.0 * scale, 4.0 * u.region.z / silhouette.source_width);
        let slope = vec2<f32>(
            silhouette_field(p + vec2<f32>(step, 0.0)).r - silhouette_field(p - vec2<f32>(step, 0.0)).r,
            silhouette_field(p + vec2<f32>(0.0, step)).r - silhouette_field(p - vec2<f32>(0.0, step)).r,
        );
        let facing = dot(slope / max(length(slope), 0.001), vec2<f32>(-0.45, -0.893));
        let foot = clamp((p.y - u.region.y) / (2.0 * u.region.w) + 0.5, 0.0, 1.0);
        let glass = inked(color, straight(filtered(p)), foot, max(-signed, 0.0) / scale, facing,
            clamp(half_width / (70.0 * scale), 0.35, 1.0));
        let alpha = coverage * clamp(sample.a, 0.0, 1.0) * silhouette.alpha;
        return vec4<f32>(encode(glass) * alpha, alpha);
    }
    // Dark backdrops lift towards white so the shape stays legible; bright
    // ones keep their translucency.
    var tint = u.color.x;
    if tint > 0.0 {
        let dark = 1.0 - smoothstep(0.10, 0.55, ambient_luma());
        let maximum = select(0.30, 0.45, u.optics.w > 0.0);
        tint = mix(tint, maximum, dark);
    }
    color = mix(color, decode(u.tint.rgb), tint);
    // A soft lighting core avoids an abrupt normal turn at a component's centre.
    let rim_distance = (max(-signed, 0.0) / scale - 0.25) / 1.65;
    let rim = exp(-0.5 * rim_distance * rim_distance);
    let light_core = max(half_width * 0.5, scale);
    let light_direction = -towards / sqrt(dot(towards, towards) + light_core * light_core);
    let facing = dot(light_direction, vec2<f32>(-0.6, -0.8));
    let reflection = u.finish.x * rim * (0.65 + 0.35 * facing);
    let lit = srgb_encode(color) + vec3<f32>(reflection);
    let alpha = coverage * clamp(sample.a, 0.0, 1.0) * silhouette.alpha;
    return vec4<f32>(encode(srgb_decode(lit)) * alpha, alpha);
}
