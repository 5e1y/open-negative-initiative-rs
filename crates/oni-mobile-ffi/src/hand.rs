//! How the photo answers a hand on the phone: a pinch past Fit or near its ceiling gives way, a pan past an edge
//! follows at a third, Fit and 100 % hold the scale a moment, and a loose view has a lawful one it comes to rest at.

/// A scale a pinch holds on a moment: the fitted one, and 100 % once it lies above Fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Detent {
    Fit,
    Hundred,
}

impl Detent {
    pub(crate) fn scale(self, fit: f64) -> f64 {
        match self {
            Detent::Fit => fit,
            Detent::Hundred => 1.0,
        }
    }
}

/// What a pinch or a pan did: the view fitted or not and its scale (1 at 100 %), the detent it has just caught, whether
/// it has just met a hard stop (the ceiling, or a pan's full overshoot), and whether it lies past what a view may rest on.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Felt {
    pub fitted: bool,
    pub scale: f64,
    pub caught: Option<Detent>,
    pub bound: bool,
    pub loose: bool,
}

/// Below Fit the scale gives way toward Fit less this share, spent at this rate as the pinch goes on.
const GIVE: f64 = 0.15;
const GIVE_RATE: f64 = 3.0;
/// From this share of the ceiling a pinch counts at `DRAG`.
const STIFF: f64 = 0.9;
/// What a move counts past a bound.
pub(crate) const DRAG: f64 = 1.0 / 3.0;
/// A detent catches the raw scale within 4 % of it and lets it go past 6 %, so its edge never buzzes.
const CATCH: f64 = 0.04;
const LET_GO: f64 = 0.06;
/// The least raw scale, as a share of Fit: a pinch held at nothing still grows again.
const LEAST: f64 = 1e-3;

/// The deepest zoom: 400 %, or eight times Fit on a photo smaller than the screen's twice.
pub(crate) fn most(fit: f64) -> f64 {
    oni_engine::viewport::RANGE.1.max(8.0 * fit)
}

/// The least scale a pinch shows, near 0.86 of Fit, which a view held by an animation may pass through.
pub(crate) fn least(fit: f64) -> f64 {
    shown(fit * LEAST, fit, most(fit))
}

/// The scale shown for the hand's raw scale `raw`.
pub(crate) fn shown(raw: f64, fit: f64, most: f64) -> f64 {
    if raw < fit {
        let over = 1.0 - raw / fit;
        fit * (1.0 - GIVE * (1.0 - (-GIVE_RATE * over).exp()))
    } else if raw > STIFF * most {
        (STIFF * most + (raw - STIFF * most) * DRAG).min(most)
    } else {
        raw
    }
}

/// The raw scale that shows `scale`, where a hand taking up a loose view starts from.
pub(crate) fn raw(scale: f64, fit: f64, most: f64) -> f64 {
    if scale < fit {
        let given = ((1.0 - scale / fit) / GIVE).clamp(0.0, 1.0 - 1e-12);
        let over = (-(1.0 - given).ln() / GIVE_RATE).min(1.0 - LEAST);
        fit * (1.0 - over)
    } else if scale > STIFF * most {
        STIFF * most + (scale - STIFF * most) / DRAG
    } else {
        scale
    }
}

/// An offset shown for the hand's raw offset `raw` on an axis whose pan reaches ±`limit`: a third past it, `reach` at most.
pub(crate) fn pan_shown(raw: f64, limit: f64, reach: f64) -> f64 {
    let past = raw.abs() - limit;
    if past <= 0.0 { raw } else { raw.signum() * (limit + (past * DRAG).min(reach)) }
}

/// The raw offset that shows `shown`.
pub(crate) fn pan_raw(shown: f64, limit: f64) -> f64 {
    let past = shown.abs() - limit;
    if past <= 0.0 { shown } else { shown.signum() * (limit + past / DRAG) }
}

/// The detent the raw scale `raw` stands in: `held` until it leaves by more than `LET_GO`, else the nearest within
/// `CATCH`; 100 % only above Fit.
pub(crate) fn detent(raw: f64, held: Option<Detent>, fit: f64) -> Option<Detent> {
    let off = |d: Detent| (raw / d.scale(fit) - 1.0).abs();
    if let Some(d) = held.filter(|d| off(*d) <= LET_GO) {
        return Some(d);
    }
    let detents = [Some(Detent::Fit), (fit < 1.0).then_some(Detent::Hundred)];
    detents.into_iter().flatten().filter(|d| off(*d) < CATCH).min_by(|a, b| off(*a).total_cmp(&off(*b)))
}

/// A pinch under way: the hand's raw scale, the detent holding it and whether it stands on a hard stop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Hand {
    pub raw: f64,
    pub caught: Option<Detent>,
    pub bound: bool,
}

/// The least raw scale a hand keeps, a share of Fit.
pub(crate) fn floor(fit: f64) -> f64 {
    fit * LEAST
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIT: f64 = 0.18;

    #[test]
    fn below_fit_a_pinch_gives_way_toward_a_floor_and_is_taken_up_where_it_stands() {
        let most = most(FIT);
        assert_eq!(shown(FIT, FIT, most), FIT);
        // Half the raw scale shows 1 − 0.15 × (1 − e^−1.5) of Fit.
        let half = shown(FIT / 2.0, FIT, most);
        assert!((half / FIT - (1.0 - 0.15 * (1.0 - (-1.5f64).exp()))).abs() < 1e-12, "{}", half / FIT);
        assert!(least(FIT) > 0.85 * FIT && least(FIT) < 0.86 * FIT);
        for r in [0.01 * FIT, 0.3 * FIT, 0.95 * FIT, FIT, 2.0, 3.7, 3.95] {
            let s = shown(r, FIT, most);
            assert!((raw(s, FIT, most) - r).abs() < 1e-9, "{r}");
        }
        // Twin: the plain ratio, no give, would show the half itself.
        assert!((half - FIT / 2.0).abs() > 0.1 * FIT);
    }

    #[test]
    fn near_the_ceiling_a_pinch_counts_a_third_and_stops_hard() {
        let most = most(FIT);
        assert_eq!(most, 4.0);
        assert_eq!(shown(3.0, FIT, most), 3.0);
        assert!((shown(3.9, FIT, most) - (3.6 + 0.3 / 3.0)).abs() < 1e-12);
        assert_eq!(shown(40.0, FIT, most), 4.0, "a hard stop");
        // Twin: a photo smaller than the screen's eighth reaches eight times its Fit.
        assert_eq!(super::most(0.9), 7.2);
    }

    #[test]
    fn a_pan_past_its_edge_follows_a_third_up_to_its_reach() {
        assert_eq!(pan_shown(80.0, 100.0, 48.0), 80.0);
        assert_eq!(pan_shown(-130.0, 100.0, 48.0), -110.0);
        assert_eq!(pan_shown(1000.0, 100.0, 48.0), 148.0);
        assert_eq!(pan_raw(pan_shown(-130.0, 100.0, 48.0), 100.0), -130.0);
        // Twin: the full move past the edge would show 130.
        assert_ne!(pan_shown(130.0, 100.0, 48.0), 130.0);
    }

    #[test]
    fn a_detent_catches_within_four_percent_and_lets_go_past_six() {
        assert_eq!(detent(FIT * 1.05, None, FIT), None);
        assert_eq!(detent(FIT * 1.03, None, FIT), Some(Detent::Fit));
        assert_eq!(detent(FIT * 1.05, Some(Detent::Fit), FIT), Some(Detent::Fit), "held until 6 %");
        assert_eq!(detent(FIT * 1.07, Some(Detent::Fit), FIT), None);
        assert_eq!(detent(0.97, None, FIT), Some(Detent::Hundred));
        // Twin: 100 % holds nothing on a photo whose Fit lies above it.
        assert_eq!(detent(0.99, None, 1.5), None);
    }
}
