//! The laboratory's recipe laid on a scan: the shares its map draws, written back as the light of a negative standing on its
//! roll's own window, so everything after reads it as any other.

use super::grid::between;
use super::*;

/// The window a recipe's shares stand on, and how much of them is laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rescue {
    /// The gains, pedestal and guard the window's densities were read at.
    pub gain: V3,
    pub pedestal: f32,
    pub log_guard: f32,
    /// The densities at the window's black, and from it to its white.
    pub black: V3,
    pub span: V3,
    /// Each layer's part in the lightness the map's detail is read off.
    pub light: V3,
    pub amount: f32,
}

impl Rescue {
    pub fn rows(&self) -> Vec<V4> {
        vec![v3(self.gain, self.pedestal), v3(self.black, self.log_guard), v3(self.span, self.amount), v3(self.light, 0.0)]
    }

    /// The densities over the window's black of the light `s`.
    pub fn densities(&self, s: V3) -> V3 {
        map(s, |c, v| -((v + self.pedestal) * self.gain[c]).max(self.log_guard).log10() - self.black[c])
    }
}

/// One pixel of `scan` at `at`, in the graph's pixels, drawn as the `drawn` map reads there: each layer's share and, in
/// alpha, how much of the pixel's own density it keeps; `place` takes the pixel's centre onto the map. Alpha kept.
pub fn rescue(scan: &Grid, at: V2, drawn: &Grid, place: [[f32; 3]; 2], k: &Rescue) -> V4 {
    let s = scan.load([at[0].floor() as i32, at[1].floor() as i32]);
    let m = between(drawn, at, place);
    let d = k.densities(rgb(s));
    let detail = m[3] * (d[0] * k.light[0] + d[1] * k.light[1] + d[2] * k.light[2]);
    let laid = map(d, |c, d| d + k.amount * ((m[c] + detail) * k.span[c] - d));
    with_alpha(map(laid, |c, d| 10f32.powf(-(d + k.black[c])) / k.gain[c] - k.pedestal), s[3])
}
