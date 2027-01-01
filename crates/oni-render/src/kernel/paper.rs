//! The paper, a look at the chain's end: the window's shares read in its curves' space, its dyes, their light, its ends.
//! Every number is baked in the paper's file (`scripts/paper-looks.py`); Lighting acts on the negative before it.

use super::inversion::decoded;
use super::*;

/// The nodes of each layer's curve, on a uniform axis of the window's share.
pub const PAPER_CURVE_NODES: usize = 256;

const LOG2_10: f32 = std::f32::consts::LOG2_10;

/// The shares read in the working space itself.
const IDENTITY: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// The window's shares printed on a paper: its curves, its dyes and their crosstalk, the light's primaries and the
/// print's ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    /// The window's light from the working space to the space the curves read, a row a channel; the identity on a paper
    /// whose curves read the working space itself.
    pub reads: [V3; 3],
    /// Each layer's dye amount over the paper's D-min along the window's share from `curve_low` by `curve_step`, held at
    /// either end.
    pub curves: [V3; PAPER_CURVE_NODES],
    pub curve_low: f32,
    pub curve_step: f32,
    /// The paper's D-min, and what each channel reads of each dye's amount, a row a channel: its Status A crosstalk.
    pub floor: V3,
    pub crosstalk: [V3; 3],
    /// Each density's light in the working space, a row a channel: the identity where each absorbs its own alone.
    pub primaries: [V3; 3],
    /// The print of the frame's pick without Lighting's points, and the paper's own white: the ends the print's light is
    /// read between.
    pub pick: V3,
    pub white: V3,
    /// A black and white print reads its luma on its three channels.
    pub luma: bool,
}

impl Paper {
    /// The uniform: the axis and the black and white flag, whether the shares change space and the matrix that changes
    /// them, the primaries, the print's ends, the dyes, then the curves.
    pub fn rows(&self) -> Vec<V4> {
        let flag = |on: bool| if on { 1.0 } else { 0.0 };
        let m = &self.primaries;
        let mut rows = vec![
            [self.curve_low, self.curve_step, flag(self.luma), flag(self.reads != IDENTITY)],
            v3(self.reads[0], 0.0),
            v3(self.reads[1], 0.0),
            v3(self.reads[2], 0.0),
            v3(m[0], 0.0),
            v3(m[1], 0.0),
            v3(m[2], 0.0),
            v3(self.pick, 0.0),
            v3(self.white, 0.0),
            v3(self.floor, 0.0),
            v3(self.crosstalk[0], 0.0),
            v3(self.crosstalk[1], 0.0),
            v3(self.crosstalk[2], 0.0),
        ];
        rows.extend(self.curves.iter().map(|c| v3(*c, 0.0)));
        rows
    }

    /// The window's `shares` in the space the curves read: their light carried there, then back to a share; a grey stays.
    pub fn read(&self, shares: V3) -> V3 {
        if self.reads == IDENTITY {
            return shares;
        }
        let light = map(shares, |_, s| decoded(s));
        map(shares, |c, _| coded(dot(self.reads[c], light)))
    }

    /// Each layer's dye amount over the D-min at `shares` as its curves read them.
    pub fn amounts(&self, shares: V3) -> V3 {
        map(shares, |c, t| {
            let f = clamp((t - self.curve_low) / self.curve_step, 0.0, (PAPER_CURVE_NODES - 1) as f32);
            let i = f.floor().min((PAPER_CURVE_NODES - 2) as f32);
            let at = i as usize;
            mix(self.curves[at][c], self.curves[at + 1][c], f - i)
        })
    }

    /// Each channel's density over the paper's D-min holding the dyes' `amounts`.
    pub fn dyed(&self, amounts: V3) -> V3 {
        map(self.floor, |c, f| f + dot(self.crosstalk[c], amounts))
    }

    /// The print holding each channel's `density`, in linear Rec. 2020: each density's light through the primaries.
    pub fn viewed(&self, density: V3) -> V3 {
        let light = viewed(density);
        [dot(self.primaries[0], light), dot(self.primaries[1], light), dot(self.primaries[2], light)]
    }

    /// The print of the window's `shares`, a black and white print on its luma; before its ends.
    pub fn printed(&self, shares: V3) -> V3 {
        let light = self.viewed(self.dyed(self.amounts(self.read(shares))));
        if self.luma { [dot(light, LUMA); 3] } else { light }
    }

    /// Each channel laid from the printed pick on pure black and the paper's white on pure white, a straight line in
    /// light through both, under the pick none, so the print stays above none.
    pub fn ended(&self, light: V3) -> V3 {
        if self.pick == [0.0; 3] && self.white == [1.0; 3] {
            return light;
        }
        map(light, |c, v| if v <= self.pick[c] { 0.0 } else { (v - self.pick[c]) / (self.white[c] - self.pick[c]) })
    }

    /// What the print shows of the window's `shares`: its light between its ends.
    pub fn shown(&self, shares: V3) -> V3 {
        self.ended(self.printed(shares))
    }
}

/// The share whose light is `light`: `decoded` undone, its straight foot carried on under none.
fn coded(light: f32) -> f32 {
    if light <= 0.0031308 { light * 12.92 } else { 1.055 * light.powf(1.0 / 2.4) - 0.055 }
}

/// The light a print holding `density` of each pure dye reflects, in linear Rec. 2020.
pub fn viewed(density: V3) -> V3 {
    density.map(|d| (-LOG2_10 * d).exp2())
}

/// One pixel's window shares printed on the paper, in linear Rec. 2020; alpha kept.
pub fn paper(t: V4, k: &Paper) -> V4 {
    with_alpha(k.shown(rgb(t)), t[3])
}

#[cfg(test)]
mod tests;
