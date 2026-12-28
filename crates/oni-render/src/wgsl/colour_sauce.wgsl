// Colour sauce, operation for operation as `cpu::colour_sauce`: a vivid pixel's strongest window share laid on Secret
// Sauce's dome, flat at its hue's plateau, the three shares moved together; alpha kept.

// The amount and the dome's white, then its cubic's powers.
struct Params { head: vec4<u32>, laid: vec4<f32>, s: vec4<f32> }

const COLOUR_SAUCE_PLATEAU: f32 = 0.45;
const COLOUR_SAUCE_SECOND: f32 = 0.32;
const COLOUR_SAUCE_RISE: f32 = 0.45;
const COLOUR_SAUCE_FROM: f32 = 0.3;
const COLOUR_SAUCE_TO: f32 = 0.7;

fn colour_sauce_px(px: vec4<f32>) -> vec4<f32> {
    let v = max(px.rgb, vec3<f32>(0.0));
    let most = max(v.r, max(v.g, v.b));
    let least = min(v.r, min(v.g, v.b));
    let spread = most - least;
    let over = max(most, 1e-4);
    let second = (v.r + v.g + v.b - most - least - least) / max(spread, 1e-4);
    let top = (COLOUR_SAUCE_PLATEAU + COLOUR_SAUCE_SECOND * second) / P.laid.y;
    let z = most / top;
    let t = min(z, 1.0);
    let bent = t + t * t * t * ((1.0 - t) * (((P.s.w * t + P.s.z) * t + P.s.y) * t + P.s.x) + P.laid.y - 1.0);
    let laid = select(bent, z + COLOUR_SAUCE_RISE * (bent - z), bent > z);
    let w = clamp((spread / over - COLOUR_SAUCE_FROM) / (COLOUR_SAUCE_TO - COLOUR_SAUCE_FROM), 0.0, 1.0);
    let gain = 1.0 + P.laid.x * (w * w * (3.0 - 2.0 * w)) * (laid * top / over - 1.0);
    return vec4<f32>(px.rgb * gain, px.a);
}
