// `lamp`: a light cut at the sensor's saturation given back part of what it held past it; alpha kept. `lamp`: the
// saturation, the gain there and the share of it where a light starts to count as cut.

struct Params { head: vec4<u32>, lamp: vec4<f32> }

fn lamp_px(s: vec4<f32>) -> vec4<f32> {
    let cut = clamp((max(s.r, max(s.g, s.b)) / P.lamp.x - P.lamp.z) / (1.0 - P.lamp.z), 0.0, 1.0);
    return vec4<f32>(s.rgb * (1.0 + (P.lamp.y - 1.0) * cut * cut), s.a);
}
