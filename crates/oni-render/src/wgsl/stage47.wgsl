// Stages 4 to 7 in one pass, operation for operation as `cpu::stage47` and the Metal kernel,
// so a difference between them is one of precision, never of formula.

struct Params {
    gain_invert: vec4<f32>,
    red: vec4<f32>,
    green_pedestal: vec4<f32>,
    blue_guard: vec4<f32>,
    low_window: vec4<f32>,
    high_points: vec4<f32>,
    shown_film: vec4<f32>,
    balance_low: vec4<f32>,
    balance_span_decompression: vec4<f32>,
    count: vec4<u32>,
}

// The window's share of density `e`, through its mid's power over the black, straight on under it.
fn apply_levels(e: f32, lv: vec3<f32>) -> f32 {
    let n = (e - lv.x) / max(lv.y - lv.x, 1e-4);
    return select(n, pow(max(n, 0.0), lv.z), n > 0.0);
}

fn apply_window(e: f32, lv: vec3<f32>, c1: f32, c3: f32) -> f32 {
    let t = apply_levels(e, lv);
    if (c1 == 0.25 && c3 == 0.75) { return t; }
    let u = clamp(t, 0.0, 1.0);
    let v = 1.0 - u;
    let curve = c1 * (4.0 * u * v * v * v) + 0.5 * (6.0 * u * u * v * v)
              + c3 * (4.0 * u * u * u * v) + u * u * u * u;
    return curve + (t - u);
}

// Stage 4: each channel's density, turned over on a positive.
fn stage47_density(s: vec4<f32>) -> vec3<f32> {
    let t = (s.rgb + P.green_pedestal.w) * P.gain_invert.xyz;
    let d = -log(max(t, vec3<f32>(P.blue_guard.w))) * LOG10_E;
    return select(P.low_window.w - d, d, P.gain_invert.w > 0.5);
}

// Stage 5: each channel's density read through its window, the share both prints read.
fn stage47_window(e: vec3<f32>) -> vec3<f32> {
    let low_points = P.low_window.xyz;
    let high_points = P.high_points.xyz;
    return vec3<f32>(apply_window(e.r, P.red.xyz, low_points.r, high_points.r),
                     apply_window(e.g, P.green_pedestal.xyz, low_points.g, high_points.g),
                     apply_window(e.b, P.blue_guard.xyz, low_points.b, high_points.b));
}

// The chroma decompression a measure reads the window's shares of the density `film` through: the windows' colour and
// the film's own, the luma held.
fn stage47_decompressed(film: vec3<f32>, e: vec3<f32>) -> vec3<f32> {
    let balance_low = P.balance_low.xyz;
    let balance_span = P.balance_span_decompression.xyz;
    let decompression = P.balance_span_decompression.w;
    let film_share = P.shown_film.y;
    if (decompression == 1.0 && film_share == 0.0) { return e; }
    let place = (film - balance_low) / balance_span;
    let neutral = balance_low + (place.r + place.g + place.b) / 3.0 * balance_span;
    let toned = stage47_window(neutral);
    let held = toned + decompression * (e - toned) + film_share * (film - neutral);
    return held + (dot(e, LUMA) - dot(held, LUMA));
}

// The window's shares go on to the pass that shows them, the pure inversion's or a paper's, else to a measure through
// the chroma decompression.
fn stage47_px(s: vec4<f32>) -> vec4<f32> {
    let film = stage47_density(s);
    let shares = stage47_window(film);
    if (P.shown_film.x > 0.5) { return vec4<f32>(shares, s.a); }
    return vec4<f32>(stage47_decompressed(film, shares), s.a);
}
