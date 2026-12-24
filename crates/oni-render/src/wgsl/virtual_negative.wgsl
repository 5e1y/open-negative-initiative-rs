// A virtual negative: the scene exposed on the film's light per chromaticity, developed on its curves
// with its DIR couplers, each layer's density coded as its own channel's light; alpha kept. Its exposure and its
// development are passes of their own where an effect lies between them.

struct Params {
    head: vec4<u32>,
    to_film: array<vec4<f32>, 3>,
    couplers: array<vec4<f32>, 3>,
    // Each layer's density on the bare film, the depth of vivid colours in w; then its span to the sensor's white.
    bare: vec4<f32>,
    span: vec4<f32>,
    // What a daylit grey at the sensor's saturation exposes each layer to, blue on a tungsten film.
    white: vec4<f32>,
}

// The table is read through `negative_table(i, j)`, which the entry point defines: the light per
// chromaticity on `head.x` square, then the two curve rows of `head.y` nodes.
fn negative_light(tc: vec2<f32>) -> vec3<f32> {
    let n = P.head.x;
    let f = tc * f32(n - 1u);
    let lo = min(vec2<u32>(floor(f)), vec2<u32>(n - 2u));
    let t = f - vec2<f32>(lo);
    let low = mix(negative_table(lo.x, lo.y).rgb, negative_table(lo.x + 1u, lo.y).rgb, t.x);
    let high = mix(negative_table(lo.x, lo.y + 1u).rgb, negative_table(lo.x + 1u, lo.y + 1u).rgb, t.x);
    return mix(low, high, t.y);
}

fn negative_curve(e: vec3<f32>, row: u32) -> vec3<f32> {
    let m = P.head.y;
    let y = P.head.x + row;
    let f = clamp((e - P.to_film[1].w) / P.to_film[2].w, vec3<f32>(0.0), vec3<f32>(1.0)) * f32(m - 1u);
    let lo = min(vec3<u32>(floor(f)), vec3<u32>(m - 2u));
    let t = f - vec3<f32>(lo);
    let r = mix(negative_table(lo.x, y).r, negative_table(lo.x + 1u, y).r, t.x);
    let g = mix(negative_table(lo.y, y).g, negative_table(lo.y + 1u, y).g, t.y);
    let b = mix(negative_table(lo.z, y).b, negative_table(lo.z + 1u, y).b, t.z);
    return vec3<f32>(r, g, b);
}

// The exposure a scene pixel lays on each layer, the film's own exposure in.
fn virtual_exposure_px(s: vec4<f32>) -> vec4<f32> {
    let xyz = vec3<f32>(dot(P.to_film[0].xyz, s.rgb), dot(P.to_film[1].xyz, s.rgb), dot(P.to_film[2].xyz, s.rgb));
    let b = xyz.x + xyz.y + xyz.z;
    let safe = max(b, 1e-10);
    let x = xyz.x / safe;
    let tc = clamp(vec2<f32>((1.0 - x) * (1.0 - x), (xyz.y / safe) / max(1.0 - x, 1e-10)), vec2<f32>(0.0), vec2<f32>(1.0));
    return vec4<f32>(negative_light(tc) * b * P.to_film[0].w, s.a);
}

// How far apart three shares lie, each held at the white: a white burnt unevenly is no colour.
fn negative_spread(share: vec3<f32>) -> f32 {
    let s = min(share, vec3<f32>(1.0));
    return max(s.x, max(s.y, s.z)) - min(s.x, min(s.y, s.z));
}

// The densities of exposures `e`, a vivid colour's lowered together toward the bare film: vivid in the scene and on the
// film both, a cast the film lays over greys being no colour.
fn deepened(d: vec3<f32>, e: vec3<f32>) -> vec3<f32> {
    let light = max(e, vec3<f32>(0.0)) / P.white.xyz;
    let code = select(1.055 * pow(light, vec3<f32>(1.0 / 2.4)) - 0.055, 12.92 * light, light <= vec3<f32>(0.0031308));
    let share = (d - P.bare.xyz) / P.span.xyz;
    let past = max(min(negative_spread(share), negative_spread(code)) - 0.0666, 0.0);
    return P.bare.xyz + (d - P.bare.xyz) * (1.0 - P.bare.w * past / (1.0 + 1.388 * past));
}

// The layers' exposures developed on the curves, the couplers acting between them.
fn virtual_development_px(e: vec4<f32>) -> vec4<f32> {
    let log = log2(max(e.rgb, vec3<f32>(0.0)) + 1e-10) * 0.30102999566398120;
    let first = negative_curve(log, 0u);
    let c = P.couplers;
    let inhibited = log - (first.x * c[0].xyz + first.y * c[1].xyz + first.z * c[2].xyz);
    let density = deepened(negative_curve(inhibited, 1u), e.rgb);
    // The light passed less the veil its reading adds (couplers[0].w).
    let veil = c[0].w;
    return vec4<f32>((1.0 + veil) * exp2(-3.3219280948873623 * density) - veil, e.a);
}

fn virtual_negative_px(s: vec4<f32>) -> vec4<f32> {
    return virtual_development_px(virtual_exposure_px(s));
}
