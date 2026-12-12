// Adaptive glass over an arbitrary silhouette, appended to the renderer's
// material shader (`iced_wgpu::shader::MATERIAL`) for `u`, `filtered` and the
// colour helpers.
//
// The silhouette texture holds, per texel, the signed distance to the outline
// in texels (negative inside) and the centre and width of the connected
// component the texel belongs to. Each component is its own lens:
// its rim folds the backdrop towards the component's centre, its body bends
// gently, and colour separates along the same direction.

struct Silhouette { source_width: f32, alpha: f32, relief: f32, unused: f32 };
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

fn lens_band(d: f32, centre: f32, width: f32) -> f32 {
    let v = (d - centre) / width;
    return exp(-0.5 * v * v);
}

// Amplitude is a fraction of component width, frequency is cycles per width.
const FLOW_AMPLITUDE: f32 = 0.24;
const FLOW_FREQUENCY: f32 = 3.35;

fn flow_hash(cell: vec2<f32>) -> vec2<f32> {
    var h = fract(cell.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
    h += dot(h, h.yzx + 33.33);
    return fract((h.xx + h.yz) * h.zy) * 2.0 - 1.0;
}

// Smooth, deterministic vector noise in glyph coordinates. There is no clock
// input, so an idle frame never needs to be redrawn for this effect.
fn flow_noise(p: vec2<f32>) -> vec2<f32> {
    let i = floor(p);
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(p));
    return mix(mix(flow_hash(i), flow_hash(i + vec2<f32>(1.0, 0.0)), f.x),
               mix(flow_hash(i + vec2<f32>(0.0, 1.0)), flow_hash(i + 1.0), f.x), f.y);
}

// Follow the actual contour, including the inside of counters. Differencing
// across several texels smooths the normal of a rasterised diagonal.
fn liquid_lens(p: vec2<f32>, signed: f32, coverage: f32, towards: vec2<f32>,
                 reach: f32, strength: f32, scale: f32, span: f32) -> vec4<f32> {
    let step = max(2.0 * scale, 4.0 * u.region.z / silhouette.source_width);
    let dx = vec2<f32>(step, 0.0);
    let dy = vec2<f32>(0.0, step);
    let grad = vec2<f32>(
        silhouette_field(p + dx).r - silhouette_field(p - dx).r,
        silhouette_field(p + dy).r - silhouette_field(p - dy).r);
    let normal = grad / max(length(grad), 0.001);
    let facing = dot(normal, vec2<f32>(-0.60, -0.80));
    let sun = max(facing, 0.0);
    let shade = max(-facing, 0.0);
    let unit = clamp(reach * 0.045, 0.65 * scale, 1.35 * scale);
    let d = max(-signed, 0.0) / unit;
    let radius = 8.0;
    let lip = 1.1;
    let absorb = vec3<f32>(0.039, 0.030, 0.018);
    let arc = lens_band(d, 0.0, radius * 0.58);
    let travel = 0.52 * arc;
    var uv = p + towards * (0.055 * u.optics.x) * (1.0 - arc) - normal * strength * travel;
    let split = normal * (u.optics.z * CHROMA_PER_DISPERSION * scale * 0.09 * arc * 0.20);
    let domain = (-towards / span) * FLOW_FREQUENCY + vec2<f32>(7.1, 4.3);
    let eddy = flow_noise(domain);
    let current = flow_noise(domain * 2.3 + eddy * 0.87);
    uv += span * u.optics.x * FLOW_AMPLITUDE * (eddy + 0.36 * current);

    // Mirror large excursions back inside the lens so neighbouring labels
    // cannot leak into the glass. Leave room for both colour taps.
    let margin = abs(split) + vec2<f32>(1.0 + 3.0 * u.optics.w);
    let extent = max(u.region.zw - margin, vec2<f32>(0.5));
    let offset = uv - u.region.xy;
    let over = max(abs(offset) - extent, vec2<f32>(0.0));
    uv = u.region.xy + clamp(offset - 2.0 * sign(offset) * over, -extent, extent);
    let sample = filtered(uv);
    let transmitted = vec3<f32>(straight(filtered(uv + split)).r,
        straight(sample).g, straight(filtered(uv - split)).b);
    // Keep the body transparent. Reflection and absorption peak at different
    // depths so that a bright lip survives over nearly white paper.
    let rim = lens_band(d, lip, lip * 0.68);
    let inner = lens_band(d, lip * 2.5, lip * 0.76);
    let bevel = lens_band(d, radius * 0.48, radius * 0.40);
    let glint = lens_band(d, radius * 0.84, radius * 0.15);
    let loss = 0.21 * (0.46 + 0.54 * shade) * bevel + inner * (0.08 + 0.095 * shade);
    let specular = rim * (0.15 + 0.52 * sun) + glint * (0.044 + 0.14 * shade);
    let light = srgb_encode(transmitted) * (1.0 - absorb - loss) + vec3<f32>(specular);
    let alpha = coverage * clamp(sample.a, 0.0, 1.0) * silhouette.alpha;
    return vec4<f32>(encode(srgb_decode(clamp(light, vec3<f32>(0.0), vec3<f32>(1.0)))) * alpha, alpha);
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
    if silhouette.relief > 0.0 {
        let span = max(2.0 * u.region.z * field.a / silhouette.source_width, scale);
        return liquid_lens(p, signed, coverage, towards, reach, strength, scale, span);
    }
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
