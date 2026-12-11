//! Springs evaluated analytically, so a value follows the curve a physical spring draws instead of an easing that only
//! resembles it.

use std::f64::consts::TAU;

/// A spring: its natural period in seconds and its damping, 1 critical.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub response: f64,
    pub damping: f64,
}

/// What is left of a travel once it counts as arrived: a thousandth, under a point on any length the window lays.
const REST: f64 = 1e-3;

impl Spring {
    /// Slint's `spring(bounce)` over `pace` seconds.
    pub fn of(pace: f32, bounce: f32) -> Spring {
        Spring { response: f64::from(pace), damping: 1.0 - f64::from(bounce) }
    }

    /// Where it stands `t` seconds after leaving `x0` at `v0`, and its speed, in that travel's units, rest at 0.
    pub fn travel(&self, x0: f64, v0: f64, t: f64) -> (f64, f64) {
        let (w, z) = (TAU / self.response, self.damping);
        if z >= 1.0 {
            let (c, e) = (v0 + w * x0, (-w * t).exp());
            return (e * (x0 + c * t), e * (v0 - w * c * t));
        }
        let wd = w * (1.0 - z * z).sqrt();
        let (e, (sin, cos)) = ((-z * w * t).exp(), (wd * t).sin_cos());
        let b = (v0 + z * w * x0) / wd;
        (e * (x0 * cos + b * sin), e * (v0 * cos - (z * w * v0 + w * w * x0) / wd * sin))
    }

    /// 0 at the start, 1 at rest.
    pub fn value(&self, t: f64) -> f64 {
        1.0 + self.travel(-1.0, 0.0, t).0
    }

    /// When what is left of a travel from rest stays under `REST`: past it nothing visible moves.
    pub fn settled_after(&self) -> f64 {
        self.settles(-1.0, 0.0)
    }

    /// When a travel from `x0` at `v0` stays under `REST`, read on its envelope, which only falls.
    pub fn settles(&self, x0: f64, v0: f64) -> f64 {
        let (w, z) = (TAU / self.response, self.damping);
        if z < 1.0 {
            let b = (v0 + z * w * x0) / (w * (1.0 - z * z).sqrt());
            return ((x0 * x0 + b * b).sqrt() / REST).ln().max(0.0) / (z * w);
        }
        // The critical envelope e^(−wt)(|x0| + |c|t) falls from 1/w on: walked a millisecond at a time from there.
        let c = (v0 + w * x0).abs();
        let mut t = 1.0 / w;
        while (-w * t).exp() * (x0.abs() + c * t) >= REST {
            t += 1e-3;
        }
        t
    }
}
