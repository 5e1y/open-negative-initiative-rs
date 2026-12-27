// `film_edge`: the film round a digital photo and the holder it is scanned in, in millimetres of a 135 frame from the
// photo's centre, `x` along the film and `y` across it.

struct Params {
    // x, y: the photo's seed; z: 1 the film, 2 the white, 4 their colours.
    head: vec4<u32>,
    // The photo's centre, a millimetre in pixels, whether the film runs down the picture.
    centre: vec4<f32>,
    // The photo's half sides, how far its perforations are moved, their phase in shares of the pitch.
    frame: vec4<f32>,
    // How far each side of the holder lies off the film's line: top, bottom, left, right.
    lie: vec4<f32>,
    bare: vec4<f32>,
    glow: vec4<f32>,
    rim: vec4<f32>,
}

// `grain_hash`'s PCG-4D: four words, exact on every device.
fn edge_hash(v0: vec4<u32>) -> vec4<u32> {
    var v = v0 * 1664525u + 1013904223u;
    v.x += v.y * v.w;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v.w += v.y * v.z;
    v = v ^ (v >> vec4<u32>(16u));
    v.x += v.y * v.w;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v.w += v.y * v.z;
    return v;
}

// Words' uniforms on -1 to 1.
fn edge_even(w: vec4<u32>) -> vec4<f32> {
    return vec4<f32>(w >> vec4<u32>(8u)) / 8388607.5 - 1.0;
}

// A line's slow, even draw at `t`.
fn edge_wander(t: f32, line: u32) -> f32 {
    let i = floor(t);
    let a = edge_even(edge_hash(vec4<u32>(bitcast<u32>(i32(i)), line, P.head.xy))).x;
    let b = edge_even(edge_hash(vec4<u32>(bitcast<u32>(i32(i) + 1), line, P.head.xy))).x;
    return mix(a, b, smoothstep(0.0, 1.0, t - i));
}

fn edge_speck(i: vec2<i32>) -> vec3<f32> {
    return edge_even(edge_hash(vec4<u32>(bitcast<vec2<u32>>(i), P.head.x, P.head.y + 7u))).xyz;
}

// The film's own grain at `q` cells, a normal's worth on each layer.
fn edge_specks(q: vec2<f32>) -> vec3<f32> {
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    let top = mix(edge_speck(i), edge_speck(i + vec2<i32>(1, 0)), f.x);
    let bottom = mix(edge_speck(i + vec2<i32>(0, 1)), edge_speck(i + vec2<i32>(1, 1)), f.x);
    return 2.4 * mix(top, bottom, f.y);
}

// A signed distance to a box of half sides `sides` round its corners by `r`, negative inside.
fn edge_rounded(at: vec2<f32>, sides: vec2<f32>, r: f32) -> f32 {
    let q = abs(at) - sides + r;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn edge_within(d: f32, soft: f32) -> f32 {
    return 1.0 - smoothstep(-soft, soft, d);
}

// One pixel at `p`, the photo's own there, or its nearest, being `s`.
fn film_edge_px(s: vec4<f32>, p: vec2<i32>) -> vec4<f32> {
    let from_centre = (vec2<f32>(p) + 0.5 - P.centre.xy) / P.centre.z;
    let m = select(from_centre, from_centre.yx, P.centre.w > 0.5);
    if (all(abs(m) < P.frame.xy - 0.4)) { return s; }
    let film_on = (P.head.z & 1u) != 0u;
    let coloured = (P.head.z & 4u) != 0u;
    let chroma = select(0.0, 1.0, coloured);
    let px = 1.0 / P.centre.z;
    var out = s.rgb;
    var hole = 1.0e3;
    var turned = 0.0;
    if (film_on) {
        let uneven = 0.010 * edge_wander(m.x * 0.6 + m.y * 0.8, 1u) + 0.006 * edge_wander((m.x - m.y) * 5.0, 2u);
        let gate = edge_within(edge_rounded(m, P.frame.xy - 0.05, 0.22) + uneven, max(0.6 * px, 0.045));
        let cell = max(px, 0.014);
        let grain = edge_specks(m / cell) * 0.014 / cell;
        let u = (m.x - P.frame.z) / 4.75 + P.frame.w;
        turned = (u - floor(u + 0.5)) * 4.75;
        hole = edge_rounded(vec2<f32>(turned, abs(m.y) - (P.frame.y + 0.5 + 1.4)), vec2<f32>(0.99, 1.4), 0.51);
        let open = edge_within(hole, max(0.6 * px, 0.01));
        let width = max(0.5 * px, 0.012);
        let off = (hole - 0.012) / width;
        let line = exp(-off * off) * 0.012 / width * (0.62 + 0.38 * edge_wander(m.x * 1.1 + m.y * 1.9, 3u));
        let lit = select(0.0, exp(-max(hole, 0.0) / 0.04) * (0.7 + 0.5 * edge_wander(m.x * 1.7 + m.y * 2.3, 4u)), hole > 0.0);
        let warm = chroma * edge_wander(m.x * 0.8 - m.y, 5u);
        let g = select(vec3<f32>(grain.x), grain * vec3<f32>(1.05, 0.95, 0.75), coloured);
        let held = (P.bare.rgb * exp(g - 0.35 * 0.014 / cell) + P.glow.rgb * lit * exp(0.9 * g)) * (1.0 - open);
        let film = held + P.rim.rgb * line * vec3<f32>(1.0 + 0.12 * warm, 1.0, 1.0 - 0.2 * warm);
        out = mix(film, out, gate);
    }
    if ((P.head.z & 2u) != 0u) {
        let held = P.frame.xy + select(vec2<f32>(-0.04), vec2<f32>(0.86, 0.74), film_on);
        let top = m.y < 0.0;
        let left = m.x < 0.0;
        let corner = select(0.0, max((abs(m.x) - (P.frame.x - 0.29)) / 1.15, 0.0), film_on);
        let across = abs(m.y) - held.y + select(P.lie.y, P.lie.x, top) * m.x / P.frame.x
            + 0.020 * edge_wander(m.x * 0.45, select(7u, 6u, top))
            + 0.006 * edge_wander(m.x * 4.0, select(9u, 8u, top))
            + corner * select(0.11, 0.05, top);
        let along = abs(m.x) - held.x + select(P.lie.w, P.lie.z, left) * m.y / P.frame.y + 0.02 * edge_wander(m.y * 0.5, select(11u, 10u, left));
        let soft_across = max(0.7 * px, 0.022 + 0.05 * corner * corner);
        let soft_along = max(0.7 * px, select(0.05, 0.075, film_on));
        let over = chroma * select(0.0, edge_within(hole, 0.02), film_on);
        let fringe = chroma * vec3<f32>(0.003, 0.002, -0.008) * (1.0 - over) + over * vec3<f32>(-0.007, 0.002, 0.003);
        let side = chroma * vec3<f32>(0.006, 0.007, -0.014);
        let cut = (1.0 - smoothstep(vec3<f32>(-soft_across), vec3<f32>(soft_across), across - fringe))
            * (1.0 - smoothstep(vec3<f32>(-soft_along), vec3<f32>(soft_along), along - side));
        out = 1.0 + (out - 1.0) * cut;
        if (film_on && across > 0.0 && abs(turned) > 0.6) {
            let width = max(0.45 * px, 0.009);
            let off = (hole - 0.004) / width;
            out *= 1.0 - 0.85 * exp(-off * off) * 0.009 / width * (1.0 - smoothstep(0.0, 0.16, across));
        }
    }
    return vec4<f32>(out, 1.0);
}
