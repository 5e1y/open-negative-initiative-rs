// `hyper_tone`: Shadows, Highlights, then Hyper-Tone, one gain on the three shares by the light around them, its map at `load1`
// read where `row_x` and `row_y` take a pixel's centre, its mean at `load2`'s one pixel; faded past the picture's edges.

struct Params { head: vec4<u32>, stops: vec4<f32>, luma: vec4<f32>, row_x: vec4<f32>, row_y: vec4<f32>, edges: vec4<f32>, zones: vec4<f32> }

const LIGHTS_FROM: f32 = 0.2;
const DARKS_TO: f32 = 0.42;

fn hyper_lit(around: f32, k: f32) -> f32 {
    let t = (around - LIGHTS_FROM) / (1.0 - LIGHTS_FROM);
    if (k == 0.0 || t <= 0.0) { return 1.0; }
    let fold = select(-0.9 * k, -2.4 * k, k < 0.0);
    return (LIGHTS_FROM + (1.0 - LIGHTS_FROM) * t / max(1.0 + fold * t, 0.1)) / around;
}

fn hyper_shaded(around: f32, k: f32) -> f32 {
    let x = clamp(around / DARKS_TO, 0.0, 1.0);
    let d = 1.0 - x;
    if (k >= 0.0) { return 1.0 + 2.6 * k * d * d; }
    return max(1.0 - d / (1.0 + 0.35 * k * d), 0.0) / max(x, 1e-3);
}

fn hyper_tone_px(v: vec4<f32>, p: vec2<i32>) -> vec4<f32> {
    let c = vec2<f32>(p) + 0.5;
    let on = vec2<f32>(dot(P.row_x.xy, c) + P.row_x.z, dot(P.row_y.xy, c) + P.row_y.z);
    let at = on - 0.5;
    let f = floor(at);
    let t = at - f;
    let q = vec2<i32>(f);
    let top = mix(load1(q), load1(q + vec2<i32>(1, 0)), t.x);
    let bottom = mix(load1(q + vec2<i32>(0, 1)), load1(q + vec2<i32>(1, 1)), t.x);
    let m = mix(top, bottom, t.y);
    let own = clamp(v.rgb, vec3<f32>(0.0), vec3<f32>(P.luma.w));
    let luma = dot(own, P.luma.xyz);
    let y = min(luma, P.stops.z);
    let z = min(0.5 * (luma + max(own.r, max(own.g, own.b))), P.stops.z);
    let near = clamp(m.b * z + m.a, 1e-3, P.stops.z);
    let zoned = hyper_lit(near, P.zones.y) * hyper_shaded(near, P.zones.x);
    let around = clamp(m.r * y + m.g, 0.0, P.stops.z) * zoned;
    let middle = clamp(load2(vec2<i32>(0, 0)).r, P.zones.z, P.zones.w);
    let stops = select(-P.stops.y * (around - middle) / (1.0 - middle), P.stops.x * (1.0 - around / middle), around < middle);
    let over = max(P.edges.xy - on, on - P.edges.zw);
    let held = clamp(1.0 - max(over.x, over.y) / P.row_x.w, 0.0, 1.0);
    return vec4<f32>(v.rgb * (exp2(stops * held / P.stops.w) * (1.0 + (zoned - 1.0) * held)), v.a);
}
