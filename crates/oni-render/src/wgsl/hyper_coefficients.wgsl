// `hyper_coefficients`: what a pixel's surroundings keep of its own lightness across an edge, then the blurred rest, and
// the photo's middle, the mean lightness read at `load1`'s one pixel, held to its span.

struct Params { head: vec4<u32>, edge: vec4<f32> }

fn hyper_coefficients_px(v: vec4<f32>, mean: vec4<f32>) -> vec4<f32> {
    let spread = max(v.g - v.r * v.r, 0.0);
    let kept = spread / (spread + P.edge.x);
    return vec4<f32>(kept, v.r * (1.0 - kept), clamp(mean.r, P.edge.y, P.edge.z), 1.0);
}
