//! Lighting on the share's own development: each move a smooth curve through the window's black and white, held, its
//! slope bounded to the ends, so a scan's grain near an end stays grain.

use super::*;

/// `t` of an interval on the arc of odds that leaves its start at slope `a` and reaches its end at `1 / a`.
fn arc(t: f32, a: f32) -> f32 {
    a * t / (1.0 + (a - 1.0) * t)
}

/// A share turned about the grey's share `grey` at slope `s` there: two arcs of odds meeting at the grey, the window's
/// ends held at slope `1 / s` and all past them unmoved.
pub fn turned(v: f32, grey: f32, s: f32) -> f32 {
    if s == 1.0 || v <= 0.0 || v >= 1.0 {
        return v;
    }
    if v < grey { grey * arc(v / grey, 1.0 / s) } else { grey + (1.0 - grey) * arc((v - grey) / (1.0 - grey), s) }
}

/// `v` with each channel's odds times what a move lays on `read`'s: a share at or past an end stays.
fn on_odds(v: f32, read: f32, moved: f32) -> f32 {
    if v <= 0.0 || v >= 1.0 {
        return v;
    }
    let (up, down) = (v * moved * (1.0 - read), (1.0 - v) * (1.0 - moved) * read);
    up / (up + down)
}

impl Negative {
    /// Each channel's share under Lighting and the colour tools: the filters and colour tools move its odds as they move
    /// those of its share read inside the foot and the shoulder, then Contrast turns the balanced share about the grey.
    pub(super) fn share_moved(&self, own: V3) -> V3 {
        let d = self.development;
        let grey = self.pivot.map(|p| 1.0 / (1.0 + (-d.share * p).exp()));
        let read = map(own, |c, v| v.max(d.foot[c]).min(d.top[c]));
        let shifted = map(d.exposures(read), |c, e| e + self.shift[c] + self.own_shift[c]);
        let developed = d.developed_on(self.coloured_on(shifted));
        let balanced = map(own, |c, v| on_odds(v, read[c], developed[c]));
        map(balanced, |c, v| turned(v, grey[c], self.slope[c] * self.own_slope[c]))
    }
}
