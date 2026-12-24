//! A virtual negative: a scene exposed on a film's spectral sensitivities, developed on its curves with its DIR
//! couplers, each layer's density read on its own channel as a masked negative's scan reads it.

use super::*;

/// The film's exposure and development. The table beside the input is `tc_nodes` square, the
/// light per chromaticity, then two rows of `curve_nodes`: each channel's density before the couplers act, then after.
#[derive(Clone, Debug, PartialEq)]
pub struct VirtualNegative {
    /// Working Rec. 2020 to XYZ adapted to the film's reference white, by rows.
    pub to_film: [V3; 3],
    /// The film's exposure as a factor of the scene's light.
    pub exposure: f32,
    /// The DIR couplers: the row's density lowers the column's log exposure.
    pub couplers: [V3; 3],
    /// The curves' first log exposure and the span to their last.
    pub log_low: f32,
    pub log_span: f32,
    pub tc_nodes: usize,
    pub curve_nodes: usize,
    /// The pedestal a negative's reading adds, taken off the light the negative passes, so the density read is the
    /// development's: a colour negative read as its sheet; none on a slide or silver.
    pub veil: f32,
    /// Each layer's density on the bare film, and from there to the sensor's white.
    pub bare: V3,
    pub span: V3,
    /// What a daylit grey at the sensor's saturation exposes each layer to, blue on a tungsten film.
    pub white: V3,
    /// How deep a vivid colour prints: its densities fall by their spread, a grey's holding; none on a slide or silver.
    pub depth: f32,
}

/// The spread a colour keeps its light under, and how the depth eases off as it grows.
const DEPTH_FROM: f32 = 0.0666;
const DEPTH_EASE: f32 = 1.388;

impl VirtualNegative {
    pub fn head(&self) -> [u32; 4] {
        [self.tc_nodes as u32, self.curve_nodes as u32, 0, 0]
    }

    pub fn rows(&self) -> Vec<V4> {
        let t = &self.to_film;
        let c = &self.couplers;
        let film = [v3(t[0], self.exposure), v3(t[1], self.log_low), v3(t[2], self.log_span)];
        let couplers = [v3(c[0], self.veil), v3(c[1], 0.0), v3(c[2], 0.0)];
        let depth = [v3(self.bare, self.depth), v3(self.span, 0.0), v3(self.white, 0.0)];
        [film, couplers, depth].concat()
    }

    /// The table's width and height as one image.
    pub fn table_size(&self) -> (usize, usize) {
        (self.tc_nodes.max(self.curve_nodes), self.tc_nodes + 2)
    }
}

/// CIE xy to the table's square coordinates, each held on 0…1.
fn quad(x: f32, y: f32) -> [f32; 2] {
    let tx = (1.0 - x) * (1.0 - x);
    let ty = y / (1.0 - x).max(1e-10);
    [clamp(tx, 0.0, 1.0), clamp(ty, 0.0, 1.0)]
}

/// The film's light for chromaticity square `tc`, read bilinearly off the table.
fn light(tc: [f32; 2], k: &VirtualNegative, table: &[V4]) -> V3 {
    let (w, _) = k.table_size();
    let n = k.tc_nodes;
    let at = |i: usize, j: usize| rgb(table[j * w + i]);
    let f = tc.map(|v| v * (n - 1) as f32);
    let lo = f.map(|v| (v.floor() as usize).min(n - 2));
    let t = [f[0] - lo[0] as f32, f[1] - lo[1] as f32];
    let lerp = |a: V3, b: V3, t: f32| map(a, |c, v| mix(v, b[c], t));
    let low = lerp(at(lo[0], lo[1]), at(lo[0] + 1, lo[1]), t[0]);
    let high = lerp(at(lo[0], lo[1] + 1), at(lo[0] + 1, lo[1] + 1), t[0]);
    lerp(low, high, t[1])
}

/// Channel `c`'s density on curve row `row` at log exposure `e`, held at the curve's ends.
fn curve(e: f32, c: usize, row: usize, k: &VirtualNegative, table: &[V4]) -> f32 {
    let (w, _) = k.table_size();
    let m = k.curve_nodes;
    let f = clamp((e - k.log_low) / k.log_span, 0.0, 1.0) * (m - 1) as f32;
    let lo = (f.floor() as usize).min(m - 2);
    let base = (k.tc_nodes + row) * w;
    mix(table[base + lo][c], table[base + lo + 1][c], f - lo as f32)
}

/// One scene pixel to the light its negative passes, each layer's density on its own channel; alpha kept.
pub fn virtual_negative(s: V4, k: &VirtualNegative, table: &[V4]) -> V4 {
    virtual_development(virtual_exposure(s, k, table), k, table)
}

/// Each layer's density one scene pixel develops on the negative.
pub fn virtual_dyes(s: V4, k: &VirtualNegative, table: &[V4]) -> V3 {
    developed_dyes(rgb(virtual_exposure(s, k, table)), k, table)
}

/// The exposure one scene pixel lays on each of the film's layers, the film's own exposure in; alpha kept.
pub fn virtual_exposure(s: V4, k: &VirtualNegative, table: &[V4]) -> V4 {
    let xyz = k.to_film.map(|row| dot(row, rgb(s)));
    let b = xyz[0] + xyz[1] + xyz[2];
    let safe = b.max(1e-10);
    with_alpha(map(light(quad(xyz[0] / safe, xyz[1] / safe), k, table), |_, v| v * b * k.exposure), s[3])
}

/// The layers' exposures `e` developed to the light their negative passes, less its reading's veil; alpha kept.
pub fn virtual_development(e: V4, k: &VirtualNegative, table: &[V4]) -> V4 {
    with_alpha(map(developed_dyes(rgb(e), k, table), |_, d| (1.0 + k.veil) * (-std::f32::consts::LOG2_10 * d).exp2() - k.veil), e[3])
}

/// Each layer's density the exposures `e` develop, its couplers acting between the curves.
fn developed_dyes(e: V3, k: &VirtualNegative, table: &[V4]) -> V3 {
    let log = map(e, |_, v| (v.max(0.0) + 1e-10).log10());
    let first = map(log, |c, e| curve(e, c, 0, k, table));
    let inhibited = map(log, |m, e| e - (0..3).map(|d| first[d] * k.couplers[d][m]).sum::<f32>());
    deepened(map(inhibited, |c, e| curve(e, c, 1, k, table)), e, k)
}

/// The densities `d` of exposures `e`, a vivid colour's lowered together toward the bare film, so it prints deeper and
/// never brighter: vivid in the scene and on the film both, a cast the film lays over greys being no colour.
fn deepened(d: V3, e: V3, k: &VirtualNegative) -> V3 {
    let printed = spread(map(d, |c, v| (v - k.bare[c]) / k.span[c]));
    let scene = spread(map(e, |c, v| screen_code(v.max(0.0) / k.white[c])));
    let past = (printed.min(scene) - DEPTH_FROM).max(0.0);
    let kept = 1.0 - k.depth * past / (1.0 + DEPTH_EASE * past);
    map(d, |c, v| k.bare[c] + (v - k.bare[c]) * kept)
}

/// How far apart three shares lie, each held at the white: a paper cuts them there, and a white burnt unevenly is no colour.
fn spread(share: V3) -> f32 {
    let s = share.map(|v| v.min(1.0));
    s[0].max(s[1]).max(s[2]) - s[0].min(s[1]).min(s[2])
}

fn screen_code(light: f32) -> f32 {
    if light <= 0.0031308 { 12.92 * light } else { 1.055 * light.powf(1.0 / 2.4) - 0.055 }
}
