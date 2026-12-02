// `zone_cells`: each cell's print light, every sample clipped to the screen's gamut as the histogram counts it;
// the sum of alpha times luminance, the sum of alpha and the pixels read, which the cell's mean divides.

struct Params {
    // Columns, rows, then the picture's width and height.
    head: vec4<u32>,
    origin: vec4<f32>,
    to0: vec4<f32>,
    to1: vec4<f32>,
    to2: vec4<f32>,
    luma: vec4<f32>,
}

fn zone_span(i: u32, n: u32, len: u32) -> vec2<u32> {
    return vec2<u32>(i * len / n, (i + 1u) * len / n);
}

fn zone_cells_px(p: vec2<i32>) -> vec4<f32> {
    let xs = zone_span(u32(p.x), P.head.x, P.head.z);
    let ys = zone_span(u32(p.y), P.head.y, P.head.w);
    let o = vec2<i32>(P.origin.xy);
    var sum = vec3<f32>(0.0);
    for (var y = ys.x; y < ys.y; y++) {
        for (var x = xs.x; x < xs.y; x++) {
            let s = load(o + vec2<i32>(i32(x), i32(y)));
            let shown = clamp(vec3<f32>(dot(P.to0.xyz, s.rgb), dot(P.to1.xyz, s.rgb), dot(P.to2.xyz, s.rgb)), vec3<f32>(0.0), vec3<f32>(1.0));
            let a = clamp(s.a, 0.0, 1.0);
            sum += vec3<f32>(a * dot(P.luma.xyz, shown), a, 1.0);
        }
    }
    return vec4<f32>(sum, 0.0);
}
