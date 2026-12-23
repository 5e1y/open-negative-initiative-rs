// `vignette`: a lens's optical vignetting, a gain in stops falling off from the frame's centre, circular in pixels.

struct Params {
    head: vec4<u32>,
    centre_half_side_stops: vec4<f32>,
}

// `at` is the pixel's centre in the frame the centre is written in.
fn vignette_px(s: vec4<f32>, at: vec2<f32>) -> vec4<f32> {
    let k = P.centre_half_side_stops;
    return vec4<f32>(s.rgb * exp2(-k.w * radial_falloff(at, k.xy, vec2<f32>(k.z), 0.0)), s.a);
}
