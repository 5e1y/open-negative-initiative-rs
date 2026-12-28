// The print's finish, operation for operation as `cpu::finish`: its Oklab chroma compressed past the threshold, then its hue
// drawn toward its family's centre, lightness kept; alpha kept.

// The compression and the bands, then each family's lower edge, centre and upper edge in degrees.
struct Params { head: vec4<u32>, k: vec4<f32>, families: array<vec4<f32>, 5> }

const FINISH_THRESHOLD: f32 = 0.10;
const FINISH_WIDTH: f32 = 0.10;
const FINISH_GATHERING: f32 = 2.5;
const FINISH_HUED_FROM: f32 = 0.02;
const FINISH_HUED_TO: f32 = 0.09;

// The degrees a hue turns to close on its family's centre.
fn finish_gathered(hue: f32, c: f32, bands: f32) -> f32 {
    var h = hue;
    if (h < P.families[0].x) { h = h + 360.0; }
    if (h >= P.families[4].z) { h = h - 360.0; }
    var at = 0;
    while (at < 4 && h >= P.families[at].z) { at = at + 1; }
    let f = P.families[at];
    let reach = select(f.x, f.z, h >= f.y) - f.y;
    let t = clamp((h - f.y) / reach, 0.0, 1.0);
    let w = clamp((c - FINISH_HUED_FROM) / (FINISH_HUED_TO - FINISH_HUED_FROM), 0.0, 1.0);
    return reach * (pow(t, FINISH_GATHERING) - t) * bands * w * w * (3.0 - 2.0 * w);
}

fn finish_light(light: vec3<f32>, k: f32, bands: f32) -> vec3<f32> {
    if (k <= 0.0 && bands <= 0.0) { return light; }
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
    var to = c;
    if (k > 0.0 && excess > 0.0) { to = FINISH_THRESHOLD + excess / (1.0 + k * excess / FINISH_WIDTH); }
    var turn = 0.0;
    // Under the first chroma no hue turns, and a grey has none to read.
    if (bands > 0.0 && to > FINISH_HUED_FROM) { turn = radians(finish_gathered(degrees(atan2(lab.z, lab.y)), to, bands)); }
    if (to == c && turn == 0.0) { return light; }
    let ab = lab.yz * (to / c);
    let turned = vec2<f32>(ab.x * cos(turn) - ab.y * sin(turn), ab.x * sin(turn) + ab.y * cos(turn));
    let back = mat3x3<f32>(
        vec3<f32>(1.0, 1.0, 1.0),
        vec3<f32>(0.3963378, -0.10556134, -0.08948418),
        vec3<f32>(0.21580376, -0.063854175, -1.2914855),
    ) * vec3<f32>(lab.x, turned);
    return mat3x3<f32>(
        vec3<f32>(2.1401404, -0.88483245, -0.048579058),
        vec3<f32>(-1.2463559, 2.1631727, -0.4544909),
        vec3<f32>(0.106431726, -0.2783616, 1.5023563),
    ) * (back * back * back);
}

fn finish_px(s: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(finish_light(s.rgb, P.k.x, P.k.y), s.a);
}
