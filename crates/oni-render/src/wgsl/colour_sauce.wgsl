// Hue bands then Colour sauce, operation for operation as `cpu::colour_sauce`: a pixel's hue drawn toward its family's
// centre between its strongest and weakest shares, then its shares moved together onto its hue's plateau; alpha kept.

// The sauce, the bands and the dome's white, then its cubic's powers, the families' edges and centres, the plateaus.
struct Params { head: vec4<u32>, laid: vec4<f32>, s: vec4<f32>, families: array<vec4<f32>, 6>, plateaus: array<vec4<f32>, 6> }

const COLOUR_SAUCE_HUED_FROM: f32 = 0.0032;
const COLOUR_SAUCE_HUED_TO: f32 = 0.6;
const COLOUR_SAUCE_RISE: f32 = 0.45;
const COLOUR_SAUCE_FROM: f32 = 0.3;
const COLOUR_SAUCE_TO: f32 = 0.7;
const COLOUR_SAUCE_PI: f32 = 3.14159265;

fn colour_sauce_eased(lo: f32, hi: f32, x: f32) -> f32 {
    let t = clamp((x - lo) / (hi - lo), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn colour_sauce_gathered(h: f32, w: f32) -> f32 {
    var at = 0;
    while (at < 5 && h >= P.families[at].z) { at = at + 1; }
    let f = P.families[at];
    let reach = select(f.x, f.z, h >= f.y) - f.y;
    let t = clamp((h - f.y) / reach, 0.0, 1.0);
    return f.y + reach * (t - w * sin(COLOUR_SAUCE_PI * t) / COLOUR_SAUCE_PI);
}

fn colour_sauce_px(px: vec4<f32>) -> vec4<f32> {
    let v = max(px.rgb, vec3<f32>(0.0));
    let most = max(v.r, max(v.g, v.b));
    let least = min(v.r, min(v.g, v.b));
    let spread = most - least;
    let over = max(most, 1e-4);
    let e = max(spread, 1e-6);
    var h = (v.r - v.g) / e + 4.0;
    if (most == v.r) { h = (v.g - v.b) / e; } else if (most == v.g) { h = (v.b - v.r) / e + 2.0; }
    if (h < P.families[0].x) { h = h + 6.0; }
    var shares = px.rgb;
    let w = P.laid.y * colour_sauce_eased(COLOUR_SAUCE_HUED_FROM, COLOUR_SAUCE_HUED_TO, spread / over);
    if (w > 0.0) {
        h = colour_sauce_gathered(h, w);
        var k = vec3<f32>(h) + vec3<f32>(5.0, 3.0, 1.0);
        k = select(k, k - 6.0, k >= vec3<f32>(6.0));
        let drawn = most - spread * clamp(min(k, 4.0 - k), vec3<f32>(0.0), vec3<f32>(1.0));
        shares = shares + (drawn - v);
    }
    let round = select(h, h + 6.0, h < 0.0);
    let one = i32(floor(round));
    let low = P.plateaus[one % 6].x;
    let top = (low + (P.plateaus[(one + 1) % 6].x - low) * colour_sauce_eased(0.0, 1.0, round - floor(round))) / P.laid.z;
    let z = most / top;
    let t = min(z, 1.0);
    let bent = t + t * t * t * ((1.0 - t) * (((P.s.w * t + P.s.z) * t + P.s.y) * t + P.s.x) + P.laid.z - 1.0);
    let laid = select(bent, z + COLOUR_SAUCE_RISE * (bent - z), bent > z);
    let gain = 1.0 + P.laid.x * colour_sauce_eased(COLOUR_SAUCE_FROM, COLOUR_SAUCE_TO, spread / over) * (laid * top / over - 1.0);
    return vec4<f32>(shares * gain, px.a);
}
