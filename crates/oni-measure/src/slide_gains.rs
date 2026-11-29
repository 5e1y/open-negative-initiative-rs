//! A slide's counted window: which readings on it can speak of the light, none black nor clipped.

/// The counted window's ends a read channel may not touch: under the floor it is the sensor's
/// black, over the ceiling a clipped light, and neither holds the light's colour.
pub const FLOOR: f32 = 0.02;
pub const CEILING: f32 = 0.98;

/// Whether a reading on the counted window can speak of the light: no channel black nor clipped.
pub fn usable(fractions: &[f32; 3]) -> bool {
    fractions.iter().all(|v| (FLOOR..=CEILING).contains(v))
}
