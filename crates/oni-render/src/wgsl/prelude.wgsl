// Shared by every kernel: Rec. 2020 luminance, and the fall of a dose from the centre to the corners.

const LUMA = vec3<f32>(0.2627, 0.6780, 0.0593);
const LOG10_E: f32 = 0.43429448190325176;

fn infinity() -> f32 {
    return bitcast<f32>(0x7f800000u);
}

// `cpu`'s `falloff`: the share of a corner's dose `at` takes, none inside `midpoint`.
fn radial_falloff(at: vec2<f32>, centre: vec2<f32>, half_side: vec2<f32>, midpoint: f32) -> f32 {
    let r = length((at - centre) / half_side) * 0.70710678;
    let t = max((r - midpoint) / (1.0 - midpoint), 0.0);
    return t * t;
}

