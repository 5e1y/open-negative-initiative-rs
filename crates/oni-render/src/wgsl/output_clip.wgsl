// `outputClip`: the hard, constant clip, the only bound above in the chain, then the print's ends laid on the clipped
// light, as `cpu::output_ended`.

struct Params { head: vec4<u32>, black: vec4<f32>, white: vec4<f32> }

fn output_clip_px(s: vec4<f32>) -> vec4<f32> {
    let clipped = clamp(s.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(P.black.xyz + clipped * (P.white.xyz - P.black.xyz), s.a);
}
