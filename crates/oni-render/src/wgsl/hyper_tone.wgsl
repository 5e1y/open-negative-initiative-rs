// `hyper_tone`: the three window shares moved together by the density their lightness' surroundings ask for, those read
// bilinearly off the photo's map, where `row_x` and `row_y` take the pixel's centre; faded past the picture's edges.

struct Params { head: vec4<u32>, stops: vec4<f32>, luma: vec4<f32>, row_x: vec4<f32>, row_y: vec4<f32>, edges: vec4<f32> }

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
    let y = min(dot(clamp(v.rgb, vec3<f32>(0.0), vec3<f32>(P.luma.w)), P.luma.xyz), P.stops.z);
    let around = clamp(m.r * y + m.g, 0.0, P.stops.z);
    let middle = m.b;
    let stops = select(-P.stops.y * (around - middle) / (1.0 - middle), P.stops.x * (1.0 - around / middle), around < middle);
    let over = max(P.edges.xy - on, on - P.edges.zw);
    let held = clamp(1.0 - max(over.x, over.y) / P.row_x.w, 0.0, 1.0);
    return vec4<f32>(v.rgb * exp2(stops * held / P.stops.w), v.a);
}
