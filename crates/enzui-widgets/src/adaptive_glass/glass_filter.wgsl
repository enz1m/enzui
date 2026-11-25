// The adaptive glass backdrop blur, at half resolution.
//
// Pass 1 (horizontal) reads the full-resolution backdrop through the linear
// sampler at the corner between four texels, so one fetch is their average (a
// free 2×2 downsample), converts it to perceptual space once, and writes the
// half-resolution target still perceptual. Pass 2 (vertical) blurs that at
// half resolution without converting again and stores the result. The glass
// composite samples the blurred target with normalized coordinates, so a
// half-size target upsamples bilinearly for free.
//
// The renderer's own `MATERIAL_FILTER` blurs at full resolution with an
// unrolled tap loop (≈ 120 texel loads and as many sRGB conversions per pixel
// for a 10 px sigma at 3×), which is too slow for several moving glass
// widgets on a mobile GPU. This one needs ~16 fetches per screen pixel for
// the same look.

struct Filter {
    // Axis of this pass, the Gaussian sigma and tap radius in output texels.
    direction: vec2<f32>,
    sigma: f32,
    radius: f32,
    // Source texels this pass may read, inclusive (x0, y0, x1, y1).
    bounds: vec4<f32>,
    // Source texels per output texel (2 in pass 1, 1 in pass 2), and 1 for
    // the first pass (reads linear premultiplied colour), 0 for the second.
    source_scale: f32,
    first: f32,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var filter_input: texture_2d<f32>;
@group(0) @binding(1) var<uniform> filter_uniform: Filter;
@group(0) @binding(2) var filter_sampler: sampler;

struct Varying {
    @builtin(position) position: vec4<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) index: u32) -> Varying {
    var corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );

    return Varying(vec4<f32>(corners[index], 0.0, 1.0));
}

// One fetch at `p` in source texel coordinates (texel centres at .5), kept
// inside the copied bounds.
fn fetch(p: vec2<f32>) -> vec4<f32> {
    let low = filter_uniform.bounds.xy + vec2<f32>(0.5);
    let high = max(filter_uniform.bounds.zw + vec2<f32>(0.5), low);
    let q = clamp(p, low, high);
    return textureSampleLevel(filter_input, filter_sampler, q / vec2<f32>(textureDimensions(filter_input)), 0.0);
}

fn perceptual(sample: vec4<f32>) -> vec4<f32> {
    if ENCODED || sample.a <= 0.0 {
        return sample;
    }

    let v = clamp(sample.rgb / sample.a, vec3<f32>(0.0), vec3<f32>(1.0));
    let encoded = select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3<f32>(0.0031308));

    return vec4<f32>(encoded * sample.a, sample.a);
}

fn stored(sample: vec4<f32>) -> vec4<f32> {
    if ENCODED || sample.a <= 0.0 {
        return sample;
    }

    let v = clamp(sample.rgb / sample.a, vec3<f32>(0.0), vec3<f32>(1.0));
    let decoded = select(pow((v + 0.055) / 1.055, vec3<f32>(2.4)), v / 12.92, v <= vec3<f32>(0.04045));

    return vec4<f32>(decoded * sample.a, sample.a);
}

fn tap(p: vec2<f32>) -> vec4<f32> {
    let s = fetch(p);
    if filter_uniform.first > 0.5 {
        return perceptual(s);
    }
    return s;
}

@fragment
fn fs_filter(input: Varying) -> @location(0) vec4<f32> {
    let k = filter_uniform.source_scale;
    // the output texel's centre in source texels: with k = 2 this is the corner
    // shared by four source texels, which the linear sampler averages
    let centre = input.position.xy * k;
    let step = filter_uniform.direction * k;
    let sigma = max(filter_uniform.sigma, 0.0001);
    let radius = i32(filter_uniform.radius);

    var total = tap(centre);
    var weight_sum = 1.0;
    // Gaussian weights by recurrence: w(i) = w(i-1) · g^(2i-1), g = exp(-1 / 2σ²)
    let g = exp(-0.5 / (sigma * sigma));
    var weight = 1.0;
    var ratio = g;
    for (var i = 1; i <= radius; i = i + 1) {
        weight = weight * ratio;
        ratio = ratio * g * g;
        let offset = step * f32(i);
        total = total + weight * (tap(centre + offset) + tap(centre - offset));
        weight_sum = weight_sum + 2.0 * weight;
    }

    let result = total / weight_sum;
    if filter_uniform.first > 0.5 {
        // stays perceptual for pass 2 (an sRGB target round-trips it unchanged)
        return result;
    }
    return stored(result);
}
