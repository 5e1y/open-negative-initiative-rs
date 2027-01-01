// `hyper_moments`: both lightnesses of the window's shares, each with its square, which one blur carries together.

struct Params { head: vec4<u32>, luma: vec4<f32>, top: vec4<f32> }

fn hyper_moments_px(v: vec4<f32>) -> vec4<f32> {
    let held = clamp(v.rgb, vec3<f32>(0.0), vec3<f32>(P.luma.w));
    let luma = dot(held, P.luma.xyz);
    let y = min(luma, P.top.x);
    let z = min(0.5 * (luma + max(held.r, max(held.g, held.b))), P.top.x);
    return vec4<f32>(y, y * y, z, z * z);
}
