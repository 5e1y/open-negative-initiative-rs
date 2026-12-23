//! How far a roll's lights stand over its bare film, read off its photos; where its whites then stand is `oni_settings::span`.

use crate::auto_levels::MINIMUM_SPAN;
pub use oni_settings::span::{placed, placed_on};

/// The share of a roll's photos, darkest lights first, whose lights give the roll's: a few photos' stay past it, as a
/// roll's own whites stand (`roll::DEPTH`).
const ROLL_LIGHTS: f32 = crate::roll::DEPTH[1];

/// The value at share `p` of `values`, the nearest rank.
fn rank(mut values: Vec<f32>, p: f32) -> f32 {
    values.sort_by(|a, b| a.total_cmp(b));
    values[((p * (values.len() - 1) as f32).round() as usize).min(values.len() - 1)]
}

/// How far over its bare film a roll's light stands, each channel's, from its photos' `blacks` and the `lights` each
/// read: where `ROLL_LIGHTS` of them end, over their median black; `None` for no photo.
pub fn roll_reach(blacks: &[[f32; 3]], lights: &[[f32; 3]]) -> Option<[f32; 3]> {
    if blacks.is_empty() || blacks.len() != lights.len() {
        return None;
    }
    let share = |of: &[[f32; 3]], c: usize, p: f32| rank(of.iter().map(|v| v[c]).collect(), p);
    Some([0, 1, 2].map(|c| (share(lights, c, ROLL_LIGHTS) - share(blacks, c, 0.5)).max(MINIMUM_SPAN)))
}
