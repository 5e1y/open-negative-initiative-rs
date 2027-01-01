// The paper, operation for operation as `cpu::paper`: each layer's dye amount off its curve at its channel's share, each
// channel reading them through the Status A crosstalk over the D-min, each density's light through the primaries, then
// its ends: the pick on pure black and the paper's white on pure white; alpha kept.

struct Params {
    head: vec4<u32>,
    curve_axis: vec4<f32>,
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

fn paper_px(t: vec4<f32>) -> vec4<f32> {
    let shares = t.rgb;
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
