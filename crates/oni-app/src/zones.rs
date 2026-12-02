//! The Zone System on the print: a zone is round(L* / 10) of the proofed print's light, X paper white, 0 its
//! black, V the middle grey; each cell of the picture takes the zone of its mean light, equal neighbours form areas.

mod areas;
#[cfg(test)]
mod tests;

pub use areas::{Label, areas, labels, outline};

/// Zones 0 to X.
pub const ZONES: usize = 11;

/// Each zone's Roman numeral.
pub const NUMERALS: [&str; ZONES] = ["0", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];

/// A cell less than this share covered by the picture, as a turned frame's corners, holds no zone.
const COVERED: f32 = 0.5;

/// CIE 1976 L* of a light relative to the screen's white.
pub fn lightness(y: f32) -> f32 {
    const EPSILON: f32 = 216.0 / 24389.0;
    if y > EPSILON { 116.0 * y.cbrt() - 16.0 } else { y * 24389.0 / 27.0 }
}

/// The light at which zone `z` (1 to X) begins: L* of 10 z − 5, where round(L* / 10) steps up.
pub fn limit(z: usize) -> f32 {
    let l = 10.0 * z as f32 - 5.0;
    if l > 8.0 { ((l + 16.0) / 116.0).powi(3) } else { l * 27.0 / 24389.0 }
}

/// The zone of a light: how many limits it reaches.
pub fn zone(y: f32) -> u8 {
    (1..ZONES).filter(|&z| y >= limit(z)).count() as u8
}

/// The zones a print reaches between its black and its white light: one wholly past either is out of reach.
pub fn reachable(black: f32, white: f32) -> [bool; ZONES] {
    std::array::from_fn(|z| {
        let below = z + 1 < ZONES && limit(z + 1) <= black;
        let above = z > 0 && limit(z) > white;
        !below && !above
    })
}

/// A picture's zones: each cell's row by row, none where the picture leaves the cell clear.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneMap {
    pub grid: [u32; 2],
    pub cells: Vec<Option<u8>>,
    /// Each zone's share of the picture's area, its cells weighed by how much of them the picture covers.
    pub shares: [f32; ZONES],
}

impl ZoneMap {
    /// The map of the cells' sums the zone kernel writes: alpha times light, alpha, pixels.
    pub fn of(grid: [u32; 2], sums: &[[f32; 4]]) -> ZoneMap {
        let mut weights = [0.0f32; ZONES];
        let cells = sums
            .iter()
            .map(|s| {
                let covered = s[2] > 0.0 && s[1] >= COVERED * s[2];
                covered.then(|| {
                    let z = zone(s[0] / s[1]);
                    weights[usize::from(z)] += s[1];
                    z
                })
            })
            .collect();
        let total: f32 = weights.iter().sum();
        let shares = weights.map(|w| if total > 0.0 { w / total } else { 0.0 });
        ZoneMap { grid, cells, shares }
    }
}

/// A picture's zones and the zones its print can reach, as one render measured them.
#[derive(Clone, Debug, PartialEq)]
pub struct Zoned {
    pub map: ZoneMap,
    pub reach: [bool; ZONES],
}
