// Lighting on the negative, operation for operation as `cpu::negative`: the density above the bare film read back to
// each layer's log exposure through the couplers, moved, its colour moved, developed again, exposed on its tone share,
// toned, then coded on the bare film's own as the light the window reads. `negative_plain` or `negative_colour` follows
// with `negative_scene`.

struct Params {
    head: vec4<u32>,
    gain_pedestal: vec4<f32>,
    black_guard: vec4<f32>,
    pivot_sense: vec4<f32>,
    slope_low: vec4<f32>,
    shift_step: vec4<f32>,
    span_origin: vec4<f32>,
    points_black_shadows: vec4<f32>,
    points_white_highlights: vec4<f32>,
    mids: vec4<f32>,
    couplers: array<vec4<f32>, 3>,
    foot: vec4<f32>,
    top: vec4<f32>,
    own_pivot: vec4<f32>,
    own_slope: vec4<f32>,
    own_shift: vec4<f32>,
    scale: vec4<f32>,
    // Exposure's gain on each channel's odds, `e^odds`, in x; the odds the vignette lays at the
    // corner in y, none of them inside the share of the half-diagonal in z.
    odds: vec4<f32>,
    centre_half_side: vec4<f32>,
    colour: vec4<f32>,
    hue_low: vec4<f32>,
    hue_high: vec4<f32>,
    sat_low: vec4<f32>,
    sat_high: vec4<f32>,
    luma_low: vec4<f32>,
    luma_high: vec4<f32>,
    knots_high: vec4<f32>,
    lows: vec4<f32>,
    bends: vec4<f32>,
    lightness: array<vec4<f32>, 32>,
    normal: array<vec4<f32>, 256>,
    after: array<vec4<f32>, 256>,
}

const NEGATIVE_CURVE_NODES: u32 = 256u;
const NEGATIVE_STEPS: u32 = 4u;
// Channel `c` of the normal curve (`after` false) or the pulled one, and its slope: held at its first node under it,
// straight on past its last.
fn negative_at(after: bool, e: f32, c: u32) -> vec2<f32> {
    let k = P.foot.w;
    if (k > 0.0) {
        let u = 1.0 / (1.0 + exp(-k * e));
        return vec2<f32>(u, k * u * (1.0 - u));
    }
    let f = (e - P.slope_low.w) / P.shift_step.w;
    if (f < 0.0) {
        if (after) { return vec2<f32>(P.after[0][c], 0.0); }
        return vec2<f32>(P.normal[0][c], 0.0);
    }
    let i = min(floor(f), f32(NEGATIVE_CURVE_NODES) - 2.0);
    let at = u32(i);
    var a = P.normal[at][c];
    var b = P.normal[at + 1u][c];
    if (after) {
        a = P.after[at][c];
        b = P.after[at + 1u][c];
    }
    return vec2<f32>(mix(a, b, f - i), (b - a) / P.shift_step.w);
}

// The share's own development read back between its foot and its shoulder: the log of exposure its odds lay.
fn negative_share_back(density: f32, c: u32) -> f32 {
    let u = clamp(density, P.foot[c], P.top[c]);
    return log(u / (1.0 - u)) / P.foot.w;
}

fn negative_back(density: f32, c: u32) -> f32 {
    if (P.foot.w > 0.0) { return negative_share_back(density, c); }
    var low = 0u;
    var high = NEGATIVE_CURVE_NODES - 1u;
    while (high - low > 1u) {
        let mid = (low + high) / 2u;
        if (P.after[mid][c] <= density) { low = mid; } else { high = mid; }
    }
    let a = P.after[low][c];
    let b = P.after[low + 1u][c];
    return P.slope_low.w + (f32(low) + (density - a) / (b - a)) * P.shift_step.w;
}

fn negative_normal(e: vec3<f32>) -> array<vec2<f32>, 3> {
    return array<vec2<f32>, 3>(negative_at(false, e.x, 0u), negative_at(false, e.y, 1u), negative_at(false, e.z, 2u));
}

fn negative_pull(n: array<vec2<f32>, 3>) -> vec3<f32> {
    let density = vec3<f32>(n[0].x, n[1].x, n[2].x);
    return vec3<f32>(
        dot(density, vec3<f32>(P.couplers[0].x, P.couplers[1].x, P.couplers[2].x)),
        dot(density, vec3<f32>(P.couplers[0].y, P.couplers[1].y, P.couplers[2].y)),
        dot(density, vec3<f32>(P.couplers[0].z, P.couplers[1].z, P.couplers[2].z)),
    );
}

fn negative_coupled() -> bool {
    return any(P.couplers[0].xyz != vec3<f32>(0.0)) || any(P.couplers[1].xyz != vec3<f32>(0.0)) || any(P.couplers[2].xyz != vec3<f32>(0.0));
}

fn negative_exposures(density: vec3<f32>) -> vec3<f32> {
    let inhibited = vec3<f32>(negative_back(density.x, 0u), negative_back(density.y, 1u), negative_back(density.z, 2u));
    if (!negative_coupled()) { return inhibited; }
    var e = inhibited + negative_pull(negative_normal(inhibited));
    for (var step = 0u; step < NEGATIVE_STEPS; step = step + 1u) {
        let n = negative_normal(e);
        let miss = e - negative_pull(n) - inhibited;
        let s = vec3<f32>(n[0].y, n[1].y, n[2].y);
        // Row m, column k: d(miss_m)/d(log_k).
        let r0 = vec3<f32>(1.0, 0.0, 0.0) - s * vec3<f32>(P.couplers[0].x, P.couplers[1].x, P.couplers[2].x);
        let r1 = vec3<f32>(0.0, 1.0, 0.0) - s * vec3<f32>(P.couplers[0].y, P.couplers[1].y, P.couplers[2].y);
        let r2 = vec3<f32>(0.0, 0.0, 1.0) - s * vec3<f32>(P.couplers[0].z, P.couplers[1].z, P.couplers[2].z);
        let ca = r1.y * r2.z - r1.z * r2.y;
        let cb = r1.z * r2.x - r1.x * r2.z;
        let cc = r1.x * r2.y - r1.y * r2.x;
        let det = r0.x * ca + r0.y * cb + r0.z * cc;
        let i0 = vec3<f32>(ca, r0.z * r2.y - r0.y * r2.z, r0.y * r1.z - r0.z * r1.y);
        let i1 = vec3<f32>(cb, r0.x * r2.z - r0.z * r2.x, r0.z * r1.x - r0.x * r1.z);
        let i2 = vec3<f32>(cc, r0.y * r2.x - r0.x * r2.y, r0.x * r1.y - r0.y * r1.x);
        e = e - vec3<f32>(dot(i0, miss), dot(i1, miss), dot(i2, miss)) / det;
    }
    return e;
}

// Each layer's density from its log exposure, the couplers' pull taken, then its own moves laid.
fn negative_developed(e: vec3<f32>) -> vec3<f32> {
    let pulled = e - negative_pull(negative_normal(e));
    let x = negative_scene(P.own_pivot.xyz + (pulled - P.own_pivot.xyz) * P.own_slope.xyz + P.own_shift.xyz);
    return vec3<f32>(negative_at(true, x.x, 0u).x, negative_at(true, x.y, 1u).x, negative_at(true, x.z, 2u).x);
}

// One pass of Highlights or Shadows over the whole window, as `cpu`'s `quarter_pass`: `t · 3.6 · p² (1 − p)` toward
// white, `t · 3.6 · p (1 − p)²` toward black.
fn negative_pass(p: f32, t: f32, high: bool) -> f32 {
    if (high) { return p + t * 3.6 * p * p * (1.0 - p); }
    return p + t * 3.6 * p * (1.0 - p) * (1.0 - p);
}

fn negative_quartered(p: f32, travel: f32, high: bool) -> f32 {
    if (abs(travel) <= 0.25) { return negative_pass(p, travel, high); }
    let first = select(-0.25, 0.25, travel > 0.0);
    return negative_pass(negative_pass(p, first, high), travel - first, high);
}

fn negative_midded(p: f32, mids: f32) -> f32 {
    if (mids == 0.0 || p < 0.0 || p > 1.0) { return p; }
    return p + mids * 16.0 * p * p * (1.0 - p) * (1.0 - p);
}

// The density, in the development's sense, on the photo's own window: each channel's tone share read between its black and
// white points, so every move after holds those ends; none while the points rest.
fn negative_pointed(density: vec3<f32>) -> vec3<f32> {
    let black = P.points_black_shadows.xyz;
    let white = P.points_white_highlights.xyz;
    if (all(black == vec3<f32>(0.0)) && all(white == vec3<f32>(0.0))) { return density; }
    let sense = P.pivot_sense.w;
    let span = P.span_origin.xyz;
    let origin = P.span_origin.w;
    let u = (vec3<f32>(origin) + sense * density / span - black) / (vec3<f32>(1.0) - black - white);
    return sense * (u - vec3<f32>(origin)) * span;
}

// The zones and the mids on the tone share.
fn negative_toned(density: vec3<f32>) -> vec3<f32> {
    let span = P.span_origin.xyz;
    let origin = P.span_origin.w;
    let zones = vec2<f32>(P.points_black_shadows.w, P.points_white_highlights.w);
    let mids = P.mids.xyz;
    if (all(zones == vec2<f32>(0.0)) && all(mids == vec3<f32>(0.0))) {
        return density;
    }
    let u = vec3<f32>(origin) + density / span;
    let tone = (u.x + u.y + u.z) / 3.0;
    var lift = 0.0;
    if (any(zones != vec2<f32>(0.0)) && tone >= 0.0 && tone <= 1.0) {
        lift = negative_quartered(negative_quartered(tone, zones.x, false), zones.y, true) - tone;
    }
    let v = u + vec3<f32>(lift);
    let toned = vec3<f32>(negative_midded(v.x, mids.x), negative_midded(v.y, mids.y), negative_midded(v.z, mids.z));
    return (toned - vec3<f32>(origin)) * span;
}

// Exposure on the tone share, its odds `u / (1 - u)` times `e^odds`: the window's ends stay; past them, none.
fn negative_exposed(density: vec3<f32>, gain: f32) -> vec3<f32> {
    if (gain == 1.0) { return density; }
    let sense = P.pivot_sense.w;
    let span = P.span_origin.xyz;
    let origin = P.span_origin.w;
    let u = vec3<f32>(origin) + sense * density / span;
    let k = vec3<f32>(gain);
    let lit = sense * (k * u / (vec3<f32>(1.0) + (k - vec3<f32>(1.0)) * u) - vec3<f32>(origin)) * span;
    return select(density, lit, u > vec3<f32>(0.0) & u < vec3<f32>(1.0));
}

// `t` of an interval on the arc of odds that leaves its start at slope `a` and reaches its end at `1 / a`.
fn negative_arc(t: f32, a: f32) -> f32 {
    return a * t / (1.0 + (a - 1.0) * t);
}

// A share turned about the grey's at slope `s` there: two arcs of odds meeting at the grey, the ends held, past them none.
fn negative_turned(v: f32, grey: f32, s: f32) -> f32 {
    if (s == 1.0 || v <= 0.0 || v >= 1.0) { return v; }
    if (v < grey) { return grey * negative_arc(v / grey, 1.0 / s); }
    return grey + (1.0 - grey) * negative_arc((v - grey) / (1.0 - grey), s);
}

// On the share's own development: the filters and colour tools move each share's odds as they move those of its share
// read inside the foot and the shoulder, a share at or past an end staying, then Contrast turns it about the grey.
fn negative_share_moved(own: vec3<f32>, pivot: vec3<f32>, slope: vec3<f32>, shift: vec3<f32>) -> vec3<f32> {
    let grey = vec3<f32>(1.0) / (vec3<f32>(1.0) + exp(-P.foot.w * pivot));
    let s = slope * P.own_slope.xyz;
    let read = min(max(own, P.foot.xyz), P.top.xyz);
    let x = negative_scene(negative_exposures(read) + shift + P.own_shift.xyz);
    let moved = vec3<f32>(negative_at(true, x.x, 0u).x, negative_at(true, x.y, 1u).x, negative_at(true, x.z, 2u).x);
    let up = own * moved * (vec3<f32>(1.0) - read);
    let down = (vec3<f32>(1.0) - own) * (vec3<f32>(1.0) - moved) * read;
    let b = select(own, up / (up + down), own > vec3<f32>(0.0) & own < vec3<f32>(1.0));
    return vec3<f32>(negative_turned(b.x, grey.x, s.x), negative_turned(b.y, grey.y, s.y), negative_turned(b.z, grey.z, s.z));
}

// Exposure's gain on the odds at `at`, the vignette's share of its own there with it.
fn negative_gain(at: vec2<f32>) -> f32 {
    if (P.odds.y == 0.0) { return P.odds.x; }
    return P.odds.x * exp(P.odds.y * radial_falloff(at, P.centre_half_side.xy, P.centre_half_side.zw, P.odds.z));
}

// `at` is the pixel's centre in the frame `centre_half_side` is written in.
fn negative_px(s: vec4<f32>, at: vec2<f32>) -> vec4<f32> {
    let sense = P.pivot_sense.w;
    let guard = P.black_guard.w;
    var density = negative_pointed(sense * (-log(max((s.rgb + P.gain_pedestal.w) * P.gain_pedestal.xyz, vec3<f32>(guard))) * LOG10_E - P.black_guard.xyz));
    let scale = P.scale.xyz;
    let slope = P.slope_low.xyz;
    let shift = P.shift_step.xyz;
    let own = any(P.own_slope.xyz != vec3<f32>(1.0)) || any(P.own_shift.xyz != vec3<f32>(0.0));
    if (any(slope != vec3<f32>(1.0)) || any(shift != vec3<f32>(0.0)) || own || NEGATIVE_COLOURS) {
        let own_density = density / scale;
        let pivot = P.pivot_sense.xyz;
        if (P.foot.w > 0.0) {
            density = negative_share_moved(own_density, pivot, slope, shift) * scale;
        } else {
            // On the stock's own development; over the shoulder a density takes the shoulder's move, under the toe's foot
            // the foot's, less the nearer the fog.
            let read = min(max(own_density, P.foot.xyz), P.top.xyz);
            let e = negative_exposures(read);
            let fog = P.after[0].xyz;
            let share = select(vec3<f32>(1.0), clamp((own_density - fog) / max(P.foot.xyz - fog, vec3<f32>(1e-6)), vec3<f32>(0.0), vec3<f32>(1.0)), own_density < P.foot.xyz);
            let developed = negative_developed(pivot + (e - pivot) * slope + shift);
            density = (own_density + share * (developed - read)) * scale;
        }
    }
    let printed = negative_toned(sense * negative_exposed(density, negative_gain(at))) + P.black_guard.xyz;
    return vec4<f32>(exp2(-3.3219280948873623 * printed), s.a);
}
