// `hyper_moments`: the lightness of the window's shares and its square, which one blur carries together.

struct Params { head: vec4<u32>, luma: vec4<f32>, top: vec4<f32> }

fn hyper_moments_px(v: vec4<f32>) -> vec4<f32> {
    let y = min(dot(clamp(v.rgb, vec3<f32>(0.0), vec3<f32>(P.luma.w)), P.luma.xyz), P.top.x);
    return vec4<f32>(y, y * y, 0.0, 1.0);
}
