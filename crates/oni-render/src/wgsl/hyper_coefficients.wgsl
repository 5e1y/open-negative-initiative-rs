// `hyper_coefficients`: what a pixel's surroundings keep of its own lightness across an edge, then the blurred rest, for
// both lightnesses.

struct Params { head: vec4<u32>, edge: vec4<f32> }

fn hyper_coefficients_px(v: vec4<f32>) -> vec4<f32> {
    let spread = max(v.ga - v.rb * v.rb, vec2<f32>(0.0));
    let kept = spread / (spread + P.edge.xy);
    let rest = v.rb * (1.0 - kept);
    return vec4<f32>(kept.x, rest.x, kept.y, rest.y);
}
