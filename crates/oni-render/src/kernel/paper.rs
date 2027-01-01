//! The paper, a look at the chain's end: each layer's dye amount read off its curve at its channel's window share, the
//! dyes' Status A crosstalk over the D-min, each density's light on its own channel through the paper's primaries, then
//! its ends: the frame's pick on pure black and the paper's white on pure white. Every curve is baked in the paper's file
//! (`scripts/paper-looks.py`); Lighting and the colour tools act on the negative before it (`negative`).

use super::*;

/// The nodes of each layer's curve, on a uniform axis of the window's share.
pub const PAPER_CURVE_NODES: usize = 256;

const LOG2_10: f32 = std::f32::consts::LOG2_10;

/// The window's shares printed on a paper: its curves, its dyes and their crosstalk, the light's primaries and the
/// print's ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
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
    /// The uniform: the axis, the primaries, the print's ends, the dyes, then the curves.
    pub fn rows(&self) -> Vec<V4> {
        let flag = |on: bool| if on { 1.0 } else { 0.0 };
        let m = &self.primaries;
        let mut rows = vec![
            [self.curve_low, self.curve_step, flag(self.luma), 0.0],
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

    /// Each layer's dye amount over the D-min at the window's `shares`.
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
        let light = self.viewed(self.dyed(self.amounts(shares)));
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
