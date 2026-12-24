//! A digital photo's film effects in named levels, the same as the film files' (owner's call): few states, each a rest
//! a film can take, so the scan each lays can be made before the hand asks for it.

use crate::virtual_film::VirtualStock;
use crate::PipelineSettings;
use crate::blocks::Grain;

/// Grain's amounts as shares of the film's own: none, half, its own, half again and twice.
const GRAIN_SHARES: [f32; 5] = [0.0, 0.5, 1.0, 1.5, 2.0];
/// Grain's widths as shares of the film's own: finer, its own and coarser.
const GRAIN_SIZE_SHARES: [f32; 3] = [0.7, 1.0, 1.35];
/// The grain a film with none of its own is offered: a new photo's.
const GRAIN_UNMEASURED: f32 = Grain::DIGITAL_AMOUNT;
/// Halation's amounts: none, low, medium and high, as the films' files name them.
pub const HALATION_AMOUNT: [f32; 4] = [0.0, 0.10, 0.31, 0.92];
/// Halation's widths on the film, in micrometres, the files' own in the middle.
pub const HALATION_SIZE: [f32; 3] = [100.0, 200.0, 400.0];
/// Bloom on a film whose sheet gives no MTF: none, then three fixed widths in micrometres.
pub(crate) const BLOOM_UNSHEETED: [f32; 4] = [0.0, 2.5, 3.4, 4.5];
/// Bloom on a film whose sheet gives its MTF, as shares of that width: none, the sheet's, half again and twice.
pub(crate) const BLOOM_SHARES: [f32; 4] = [0.0, 1.0, 1.5, 2.0];
/// Shooting exposure's notches, in stops: a third of a stop from two under to two over.
pub(crate) const EXPOSURE_THIRDS: i32 = 6;

/// Grain's amounts on `stock`: none, its own and its shares.
pub fn grain(stock: VirtualStock) -> [f32; 5] {
    let own = stock.effects().grain.amount;
    let own = if own > 0.0 { own } else { GRAIN_UNMEASURED };
    GRAIN_SHARES.map(|k| (k * own).min(Grain::AMOUNT_RANGE.1))
}

/// Grain's widths on `stock`, in micrometres: its own, one finer and one coarser.
pub fn grain_size(stock: VirtualStock) -> [f32; 3] {
    let own = stock.effects().grain.size;
    GRAIN_SIZE_SHARES.map(|k| (k * own).clamp(Grain::SIZE_RANGE.0, Grain::SIZE_RANGE.1))
}

/// Bloom's widths on `stock`: its sheet's own and its multiples where its file gives one, else the fixed ones.
pub fn bloom(stock: VirtualStock) -> [f32; 4] {
    let sheet = stock.effects().bloom.size;
    if sheet > 0.0 { BLOOM_SHARES.map(|k| k * sheet) } else { BLOOM_UNSHEETED }
}

/// Shooting exposure's notches, from two stops under to two over.
pub fn exposure() -> Vec<f32> {
    (-EXPOSURE_THIRDS..=EXPOSURE_THIRDS).map(|i| i as f32 / 3.0).collect()
}

/// The index of the level nearest `value`.
pub fn nearest(levels: &[f32], value: f32) -> usize {
    (0..levels.len()).min_by(|&a, &b| (levels[a] - value).abs().total_cmp(&(levels[b] - value).abs())).unwrap_or(0)
}

/// `levels`' value nearest `value`.
pub fn snapped(levels: &[f32], value: f32) -> f32 {
    levels[nearest(levels, value)]
}

/// `s` with every film effect and its shooting exposure on its nearest level; a photo on no virtual film as it is.
pub(crate) fn on_levels(s: &PipelineSettings) -> PipelineSettings {
    let Some(film) = s.film() else { return s.clone() };
    let mut out = s.clone();
    out.grain.amount = snapped(&grain(film.stock), s.grain.amount);
    out.grain.size = snapped(&grain_size(film.stock), s.grain.size);
    out.halation.amount = snapped(&HALATION_AMOUNT, s.halation.amount);
    out.halation.size = snapped(&HALATION_SIZE, s.halation.size);
    out.bloom.size = snapped(&bloom(film.stock), s.bloom.size);
    if let Some(f) = out.virtual_film.as_mut() {
        f.exposure = snapped(&exposure(), f.exposure);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;

    #[test]
    fn every_films_rests_lie_on_the_levels_and_a_value_off_them_snaps_to_the_nearest() {
        for stock in VirtualStock::all() {
            let picked = PipelineSettings::rest(ConversionMode::Digital, true).picking(stock);
            assert_eq!(on_levels(&picked), picked, "{stock:?}'s rests lie on the levels");
        }
        let mut off = PipelineSettings::rest(ConversionMode::Digital, true).picking(VirtualStock::of("kodak-portra-800"));
        let own = off.grain;
        (off.grain.amount, off.grain.size, off.halation.size) = (1.4 * own.amount, 0.8 * own.size, 260.0);
        off.virtual_film.as_mut().unwrap().exposure = 0.4;
        let on = on_levels(&off);
        assert_eq!((on.grain.amount, on.grain.size), (1.5 * own.amount, 0.7 * own.size), "half again its film's grain, finer");
        assert_eq!((on.halation.size, on.film().unwrap().exposure), (200.0, 1.0 / 3.0));
        // Twin: a value already on a level stays where it is.
        assert_eq!(on_levels(&on), on);
        assert_ne!(on, off);
    }

    #[test]
    fn the_neutral_film_glows_on_the_low_notch_and_the_digital_one_lays_no_effect() {
        let neutral = VirtualStock::NEUTRAL.effects();
        assert_eq!((neutral.halation.amount, neutral.halation.size), (HALATION_AMOUNT[1], HALATION_SIZE[1]));
        assert_eq!(neutral.grain.amount, crate::blocks::Grain::DIGITAL_AMOUNT, "its grain as before");
        let digital = VirtualStock::of("digital").effects();
        assert!(digital.halation.amount == 0.0 && digital.bloom.size == 0.0 && digital.grain.amount == 0.0, "{digital:?}");
        // A new photo opens on the neutral film's rests; the menu lists it first, Digital next.
        assert_eq!(PipelineSettings::rest(ConversionMode::Digital, true).halation, neutral.halation);
        assert_eq!(VirtualStock::all()[..2], [VirtualStock::NEUTRAL, VirtualStock::of("digital")]);
        // Twin: by name alone Digital would come first.
        assert!(VirtualStock::of("digital").name() < VirtualStock::NEUTRAL.name());
    }
}
