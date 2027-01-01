// The paper, operation for operation as `cpu::paper`: the shares read in the curves' space, each layer's dye amount, the
// crosstalk over the D-min, the light through the primaries, then the ends, pure black and pure white; alpha kept.

struct Params {
    head: vec4<u32>,
    curve_axis: vec4<f32>,
    reads: array<vec4<f32>, 3>,
    primaries: array<vec4<f32>, 3>,
    pick: vec4<f32>,
    white: vec4<f32>,
    floor: vec4<f32>,
    crosstalk: array<vec4<f32>, 3>,
    curves: array<vec4<f32>, 256>,
}

const PAPER_CURVE_NODES: f32 = 256.0;
fn paper_layer(share: f32, c: u32) -> f32 {
    let f = clamp((share - P.curve_axis.x) / P.curve_axis.y, 0.0, PAPER_CURVE_NODES - 1.0);
    let i = min(floor(f), PAPER_CURVE_NODES - 2.0);
    let at = u32(i);
    return mix(P.curves[at][c], P.curves[at + 1u][c], f - i);
}

// The window's shares in the space the curves read: their light carried there, then back to shares.
fn paper_read(shares: vec3<f32>) -> vec3<f32> {
    let power = pow(max((shares + 0.055) / 1.055, vec3<f32>(0.0)), vec3<f32>(2.4));
    let working = select(power, shares / 12.92, shares <= vec3<f32>(0.04045));
    let light = vec3<f32>(dot(P.reads[0].xyz, working), dot(P.reads[1].xyz, working), dot(P.reads[2].xyz, working));
    let code = 1.055 * pow(max(light, vec3<f32>(0.0031308)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(code, light * 12.92, light <= vec3<f32>(0.0031308));
}

fn paper_px(t: vec4<f32>) -> vec4<f32> {
    var shares = t.rgb;
    if (P.curve_axis.w > 0.5) {
        shares = paper_read(shares);
    }
    let amounts = vec3<f32>(paper_layer(shares.x, 0u), paper_layer(shares.y, 1u), paper_layer(shares.z, 2u));
    let density = P.floor.xyz + vec3<f32>(dot(P.crosstalk[0].xyz, amounts), dot(P.crosstalk[1].xyz, amounts), dot(P.crosstalk[2].xyz, amounts));
    let light = exp2(-3.3219280948873623 * density);
    var out = vec3<f32>(dot(P.primaries[0].xyz, light), dot(P.primaries[1].xyz, light), dot(P.primaries[2].xyz, light));
    if (P.curve_axis.z > 0.5) {
        out = vec3<f32>(dot(out, LUMA));
    }
    let pick = P.pick.xyz;
    let white = P.white.xyz;
    if (any(pick != vec3<f32>(0.0)) || any(white != vec3<f32>(1.0))) {
        out = select((out - pick) / (white - pick), vec3<f32>(0.0), out <= pick);
    }
    return vec4<f32>(out, t.a);
}
