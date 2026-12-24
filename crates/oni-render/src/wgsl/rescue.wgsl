// `rescue`: the shares a recipe's map draws, read bilinearly where `row_x` and `row_y` map the pixel's centre, written back
// as light on the roll's window; alpha kept.

struct Params {
    head: vec4<u32>,
    gain_pedestal: vec4<f32>,
    black_guard: vec4<f32>,
    span_amount: vec4<f32>,
    light: vec4<f32>,
    row_x: vec4<f32>,
    row_y: vec4<f32>,
}

fn rescue_px(p: vec2<i32>) -> vec4<f32> {
    let s = load(p);
    let c = vec2<f32>(p) + 0.5;
    let at = vec2<f32>(dot(P.row_x.xy, c) + P.row_x.z, dot(P.row_y.xy, c) + P.row_y.z) - 0.5;
    let f = floor(at);
    let t = at - f;
    let q = vec2<i32>(f);
    let top = mix(load1(q), load1(q + vec2<i32>(1, 0)), t.x);
    let bottom = mix(load1(q + vec2<i32>(0, 1)), load1(q + vec2<i32>(1, 1)), t.x);
    let m = mix(top, bottom, t.y);
    let seen = max((s.rgb + P.gain_pedestal.w) * P.gain_pedestal.xyz, vec3<f32>(P.black_guard.w));
    let d = -log(seen) * 0.4342944819 - P.black_guard.xyz;
    let share = m.rgb + m.a * dot(d, P.light.xyz);
    let laid = d + P.span_amount.w * (share * P.span_amount.xyz - d);
    let light = exp(-(laid + P.black_guard.xyz) * 2.302585093) / P.gain_pedestal.xyz - P.gain_pedestal.w;
    return vec4<f32>(light, s.a);
}
