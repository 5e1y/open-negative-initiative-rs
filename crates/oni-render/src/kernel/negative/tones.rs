//! The tones Lighting lays on the negative's density, each read on its tone share: first the photo's own window, its
//! black and white points; then Exposure held at that window's ends, and the zones and the mids.

use super::*;

/// The window's share a unit of tone spans on the share's own development: the lightness's eight units run from half
/// the window under its black to half past its white, where the inversion carries the light on.
pub(crate) const SHARE_TONE: f32 = 0.25;

impl Negative {
    /// Exposure on `density`'s tone share in the development's sense, its odds taken by `odds`: the window's black and
    /// white stay, the tones by each scale about it as by a gain, monotone however far; past the ends, none.
    pub fn exposed(&self, density: V3) -> V3 {
        if self.odds == 0.0 {
            return density;
        }
        let k = self.odds.exp();
        map(density, |c, d| {
            let u = self.origin + self.sense * d / self.span[c];
            if !(u > 0.0 && u < 1.0) {
                return d;
            }
            self.sense * (k * u / (1.0 + (k - 1.0) * u) - self.origin) * self.span[c]
        })
    }

    /// Whether the points, zones or mids lay any density.
    pub fn tones(&self) -> bool {
        self.points() || self.zones != [0.0; 2] || self.mids != [0.0; 3]
    }

    fn points(&self) -> bool {
        self.points_black != [0.0; 3] || self.points_white != [0.0; 3]
    }

    /// `density`, in the development's sense, on the photo's own window: each channel's tone share read between its black
    /// and white points, so every move after holds those ends; none while the points rest.
    pub fn pointed(&self, density: V3) -> V3 {
        if !self.points() {
            return density;
        }
        map(density, |c, d| {
            let u = (self.origin + self.sense * d / self.span[c] - self.points_black[c]) / (1.0 - self.points_black[c] - self.points_white[c]);
            self.sense * (u - self.origin) * self.span[c]
        })
    }

    /// The density above the bare film Lighting's zones and mids leave, each read on its tone share.
    pub fn toned(&self, density: V3) -> V3 {
        if self.zones == [0.0; 2] && self.mids == [0.0; 3] {
            return density;
        }
        let u = map(density, |c, d| self.origin + d / self.span[c]);
        let tone = (u[0] + u[1] + u[2]) / 3.0;
        let lift = if self.zones != [0.0; 2] && (0.0..=1.0).contains(&tone) {
            quartered(quartered(tone, self.zones[0], false), self.zones[1], true) - tone
        } else {
            0.0
        };
        map(u, |c, v| (midded(v + lift, self.mids[c]) - self.origin) * self.span[c])
    }

    /// The tone a colour `about` the pivot is read at on the print's lightness: on a film's development its layers' luma
    /// weight; on the share's own the share the inversion shows its luminance at, off the grey's by `SHARE_TONE` a unit.
    pub fn tone_of(&self, about: V3) -> f32 {
        let d = self.development;
        if d.share <= 0.0 {
            return dot(about, LUMA);
        }
        let light = map(about, |c, a| super::super::inversion::decoded(1.0 / (1.0 + (-d.share * (self.pivot[c] + a)).exp())));
        (super::super::neutral_negative::screen_code(dot(light, LUMA)) - dot(self.share_grey(), LUMA)) / SHARE_TONE
    }

    /// The share each layer holds the reference grey at on the share's own development.
    pub(crate) fn share_grey(&self) -> V3 {
        self.pivot.map(|p| 1.0 / (1.0 + (-self.development.share * p).exp()))
    }
}
