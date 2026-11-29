// Secret Sauce, operation for operation as `cpu::shoulder`: each window share moved `m` of the way to the bend
// x + x³ ((1 − x) S(x) + W − 1), carried on under 0 as it is and past 1 along the bend's slope there; alpha kept.

// `m`, `W − 1` and the slope at the white less 1, then S's powers.
struct Params { head: vec4<u32>, laid: vec4<f32>, s: vec4<f32> }

fn shoulder_px(px: vec4<f32>) -> vec4<f32> {
    let x = px.rgb;
    let t = clamp(x, vec3<f32>(0.0), vec3<f32>(1.0));
    let s = ((P.s.w * t + P.s.z) * t + P.s.y) * t + P.s.x;
    let bend = t + t * t * t * ((vec3<f32>(1.0) - t) * s + P.laid.y);
    return vec4<f32>(x + P.laid.x * (bend - t + max(x - vec3<f32>(1.0), vec3<f32>(0.0)) * P.laid.z), px.a);
}
