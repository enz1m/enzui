// The picture around clear glass, on a coarse grid over the frame:
// its mean colour, and in alpha twice the spread of its brightness.

@group(0) @binding(0) var frame: texture_2d<f32>;

@vertex
fn vs_ambient(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32(index / 2u) * 4.0 - 1.0, f32(index % 2u) * 4.0 - 1.0);
    return vec4<f32>(corner, 0.0, 1.0);
}

fn shown(c: vec3<f32>) -> vec3<f32> {
    if ENCODED {
        return c;
    }
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

@fragment
fn fs_ambient(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(frame));
    let cell = size / AMBIENT;
    let at = position.xy * cell;
    var sum = vec4<f32>(0.0);
    var weight = 0.0;
    for (var y = -5; y <= 5; y++) {
        for (var x = -5; x <= 5; x++) {
            let step = vec2<f32>(f32(x), f32(y)) * 0.62;
            let texel = clamp(at + step * cell, vec2<f32>(0.0), size - 1.0);
            let color = shown(clamp(textureLoad(frame, vec2<i32>(texel), 0).rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
            let light = dot(color, vec3<f32>(0.299, 0.587, 0.114));
            let w = exp(-0.2 * dot(step, step));
            sum += vec4<f32>(color, light * light) * w;
            weight += w;
        }
    }
    let mean = sum / weight;
    let light = dot(mean.rgb, vec3<f32>(0.299, 0.587, 0.114));
    return vec4<f32>(mean.rgb, 2.0 * sqrt(max(mean.a - light * light, 0.0)));
}
