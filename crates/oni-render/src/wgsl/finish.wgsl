// The print's finish, operation for operation as `cpu::finish`: its Oklab chroma compressed past the threshold, lightness
// and hue kept, then each channel laid between its black and its white; alpha kept.

struct Params { head: vec4<u32>, black: vec4<f32>, white: vec4<f32> }

const FINISH_THRESHOLD: f32 = 0.10;
const FINISH_WIDTH: f32 = 0.10;

fn finish_compressed(light: vec3<f32>, k: f32) -> vec3<f32> {
    if (k <= 0.0) { return light; }
    let lms = mat3x3<f32>(
        vec3<f32>(0.61668844, 0.26514020, 0.100150645),
        vec3<f32>(0.36015907, 0.6358565, 0.20400432),
        vec3<f32>(0.023043294, 0.099030234, 0.6963247),
    ) * light;
    let lab = mat3x3<f32>(
        vec3<f32>(0.21045426, 1.9779985, 0.025904037),
        vec3<f32>(0.7936178, -2.4285922, 0.78277177),
        vec3<f32>(-0.004072047, 0.4505937, -0.80867577),
    ) * (sign(lms) * pow(abs(lms), vec3<f32>(1.0 / 3.0)));
    let c = length(lab.yz);
    let excess = c - FINISH_THRESHOLD;
    if (excess <= 0.0) { return light; }
    let to = FINISH_THRESHOLD + excess / (1.0 + k * excess / FINISH_WIDTH);
    let back = mat3x3<f32>(
        vec3<f32>(1.0, 1.0, 1.0),
        vec3<f32>(0.3963378, -0.10556134, -0.08948418),
        vec3<f32>(0.21580376, -0.063854175, -1.2914855),
    ) * vec3<f32>(lab.x, lab.yz * (to / c));
    return mat3x3<f32>(
        vec3<f32>(2.1401404, -0.88483245, -0.048579058),
        vec3<f32>(-1.2463559, 2.1631727, -0.4544909),
        vec3<f32>(0.106431726, -0.2783616, 1.5023563),
    ) * (back * back * back);
}

fn finish_px(s: vec4<f32>) -> vec4<f32> {
    let light = finish_compressed(s.rgb, P.black.w);
    return vec4<f32>(P.black.xyz + light * (P.white.xyz - P.black.xyz), s.a);
}
