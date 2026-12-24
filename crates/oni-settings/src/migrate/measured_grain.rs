//! Before format 105 a film's grain rested on what photographers report of it, on levels every film shared; it rests on its
//! maker's figure now, its levels shares of it: a stored grain keeps its share of its film's former rest, on the nearest.

use super::chain::{FILM_GRAIN_VERSION, MEASURED_GRAIN_VERSION};
use crate::blocks::{Grain, Halation};
use crate::effect_levels::{HALATION_AMOUNT, grain, grain_size, snapped};
use crate::{PipelineSettings, VirtualStock};

/// The neutral film's halation before this format, the level a glow drawn from its lamps' cut light needed to show.
const FORMER_NEUTRAL_HALATION: f32 = HALATION_AMOUNT[2];

/// Each film's grain before this format, by the amount and the width a survey gave it.
const FORMER: [(f32, f32, &[&str]); 10] = [
    (0.11, 19.0, &[
        "fujifilm-160ns", "fujifilm-acros-ii", "fujifilm-fujicolor-100", "fujifilm-reala-ace",
        "fujifilm-superia-reala", "fujifilm-superia-100", "ilford-delta-100", "ilford-ortho-plus",
        "ilford-pan-f-plus", "kodak-ektar-100", "kodak-portra-160", "kodak-portra-160nc", "kodak-portra-160vc",
        "kodak-tmax-100", "kodak-vision3-50d",
    ]),
    (0.1719, 19.0, &[
        "fujifilm-pro-160ns",
    ]),
    (0.1719, 24.0, &[
        "fujifilm-160nc", "fujifilm-160nl", "fujifilm-160npc", "fujifilm-200", "fujifilm-neopan-ortho",
        "fujifilm-nexia-a200", "fujifilm-pro-160c", "fujifilm-pro-160nc", "fujifilm-pro-160nh", "fujifilm-pro-160s",
        "fujifilm-superia-premium-400", "fujifilm-superia-venus-400", "fujifilm-xtra-400", "fujifilm-superia-200",
        "ilford-fp4-plus", "ilford-xp2-super", "kodak-portra-400", "kodak-portra-400nc", "kodak-portra-400vc",
        "kodak-tmax-400", "kodak-verita-200d", "kodak-vision3-200t", "kodak-vision3-250d",
    ]),
    (0.1719, 30.0, &[
        "fujifilm-c200",
    ]),
    (0.2545, 24.0, &[
        "foma-fomapan-cine-100", "foma-fomapan-100", "fujifilm-neopan-400", "fujifilm-new-pro-400",
        "fujifilm-nexia-400", "fujifilm-pro-400h", "ilford-delta-400",
    ]),
    (0.2545, 30.0, &[
        "foma-fomapan-200", "foma-retropan-320", "fujifilm-400", "fujifilm-pro-800z", "fujifilm-superia-venus-800",
        "fujifilm-xtra-800", "ilford-hp5-plus", "kodak-tri-x-320", "kodak-double-x", "kodak-gold-200",
        "kodak-portra-800", "kodak-portra-800-push-1", "kodak-portra-800-push-2", "kodak-ultramax-400",
        "kodak-vision3-500t",
    ]),
    (0.3783, 30.0, &[
        "foma-fomapan-cine-400", "foma-fomapan-400", "fujifilm-natura-1600", "fujifilm-nexia-zoom-master-800",
        "fujifilm-pro-800",
    ]),
    (0.3783, 38.0, &[
        "foma-cine-ortho-400", "foma-ortho-400", "fujifilm-neopan-1600", "fujifilm-superia-1600", "ilford-sfx-200",
        "kodak-tri-x-400",
    ]),
    (0.5708, 38.0, &[
        "kodak-tmax-p3200",
    ]),
    (0.5708, 48.0, &[
        "ilford-delta-3200",
    ]),
];

/// The grain `stock` rested on before this format; a film of the person's own files on the one it still states.
fn former(stock: VirtualStock) -> Grain {
    let surveyed = FORMER.iter().find(|(.., keys)| keys.contains(&stock.key()));
    surveyed.map_or(stock.effects().grain, |(amount, size, _)| Grain { amount: *amount, size: *size })
}

/// `settings` of `version` with its grain at the share of its film's own it held; a scan's left, its mode rendering none.
pub fn caught_up(version: i64, mut settings: PipelineSettings) -> PipelineSettings {
    // An older photo's grain at rest already took its film's of this format.
    let measured = !(FILM_GRAIN_VERSION..MEASURED_GRAIN_VERSION).contains(&version);
    let Some(film) = settings.film().filter(|_| !measured) else { return settings };
    let (was, own) = (former(film.stock), film.stock.effects().grain);
    if was.amount > 0.0 {
        settings.grain.amount = snapped(&grain(film.stock), settings.grain.amount / was.amount * own.amount);
    }
    settings.grain.size = snapped(&grain_size(film.stock), settings.grain.size / was.size * own.size);
    let rest = Halation { amount: FORMER_NEUTRAL_HALATION, size: Halation::SIZE_REST };
    if film.stock == VirtualStock::NEUTRAL && settings.halation == rest {
        settings.halation = film.stock.effects().halation;
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ConversionMode;

    fn on(stock: VirtualStock, grain: (f32, f32)) -> PipelineSettings {
        let mut s = PipelineSettings::rest(ConversionMode::Digital, true).picking(stock);
        s.grain = Grain { amount: grain.0, size: grain.1 };
        s
    }

    #[test]
    fn a_grain_at_its_films_former_rest_takes_its_new_one_and_a_hands_keeps_its_share() {
        let older = MEASURED_GRAIN_VERSION - 1;
        let tmax = VirtualStock::of("kodak-tmax-100");
        let own = tmax.effects().grain;
        assert_eq!(caught_up(older, on(tmax, (0.11, 19.0))).grain, own, "at rest");
        // Two former levels up, 2.3 times its rest, on a grain twice as wide: the strongest and the coarsest.
        let hand = caught_up(older, on(tmax, (0.2545, 38.0))).grain;
        assert_eq!((hand.amount, hand.size), (grain(tmax)[4], grain_size(tmax)[2]));
        assert_eq!(caught_up(older, on(tmax, (0.0, 19.0))).grain.amount, 0.0, "none stays none");
        // Twins: this format's own values stay, and so does a scan's grain, none of a film's.
        let now = on(tmax, (0.2545, 38.0));
        assert_eq!(caught_up(MEASURED_GRAIN_VERSION, now.clone()), now);
        let mut scan = PipelineSettings::rest(ConversionMode::Negative, true);
        scan.grain.amount = 0.3;
        assert_eq!(caught_up(older, scan.clone()), scan);
    }

    #[test]
    fn every_shipped_films_former_rest_becomes_its_own_and_the_neutral_films_halation_its_low_one() {
        let older = MEASURED_GRAIN_VERSION - 1;
        for stock in VirtualStock::all() {
            let was = former(stock);
            assert_eq!(caught_up(older, on(stock, (was.amount, was.size))).grain, stock.effects().grain, "{stock:?}");
        }
        let mut s = PipelineSettings::rest(ConversionMode::Digital, true);
        s.halation = Halation { amount: 0.31, size: 200.0 };
        assert_eq!(caught_up(older, s.clone()).halation.amount, 0.10);
        // Twin: a halation the hand laid stays.
        s.halation.amount = 0.92;
        assert_eq!(caught_up(older, s.clone()).halation, s.halation);
    }
}
