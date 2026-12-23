//! A colour roll laid on a film's earlier spans takes today's, its stock's own or the generic film's, its base, its lights,
//! its choice of whites and the hand's moves kept; one on its own lights keeps its picture.

use super::chain::ONE_FILM_VERSION;
use super::whites::{spans, widened};
use crate::frame::{RollReference, Whites};
use crate::span::placed;
use crate::virtual_film::StockReference;
use crate::{ConversionMode, PipelineSettings};

/// `settings` of `version` on today's film, those of this format as stored.
pub fn caught_up(version: i64, settings: PipelineSettings) -> PipelineSettings {
    if version >= ONE_FILM_VERSION { settings } else { today(settings) }
}

/// A colour negative on today's spans of the stock its reference names.
pub(super) fn today(mut settings: PipelineSettings) -> PipelineSettings {
    if settings.mode != ConversionMode::Negative {
        return settings;
    }
    let Some(stood) = settings.roll_reference.take() else { return settings };
    let was = spans(&stood);
    let on = laid(stood);
    if spans(&on) != was {
        widened(&mut settings, was, spans(&on));
    }
    settings.roll_reference = Some(on);
    settings
}

/// `r` on its stock's film of today, and the other decode it keeps.
fn laid(mut r: RollReference) -> RollReference {
    r.kept = r.kept.map(|k| Box::new(laid(*k)));
    let Some(was) = r.film else { return r };
    let Some(film) = StockReference::laid_roll(r.stock.as_deref(), false).map(|g| g.spans()).filter(|film| *film != was) else { return r };
    let on = RollReference { film: Some(film), ..r };
    match (on.whites, on.lights) {
        (Whites::Extremes, _) => on,
        (Whites::Film, Some(_)) => placed(on),
        // Its lights unread, it keeps the reach green had on it, which a fitted photo's own lights gave.
        (Whites::Film, None) => {
            let reach = spans(&on)[1] / film[1];
            RollReference { white: [0, 1, 2].map(|c| (on.black[c] + film[c] * reach).min(1.0)), ..on }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis::graduation;
    use crate::frame::Lights;

    const BLACK: [f32; 3] = [0.2, 0.25, 0.3];
    /// The nine sheets' mean, which every roll stood on.
    const FORMER: [f32; 3] = [0.345, 0.364, 0.395];

    fn stood(film: [f32; 3], whites: Whites, lights: Option<[f32; 3]>) -> RollReference {
        let r = RollReference { black: BLACK, white: [0, 1, 2].map(|c| BLACK[c] + film[c]), base: Some(BLACK), generic: true, film: Some(film), whites, ..Default::default() };
        match lights {
            Some(at) => placed(RollReference { lights: Some(Lights::At(at)), ..r }),
            None => r,
        }
    }

    /// A photo standing on `r`, each window `stretch` of the reference's.
    fn photo(r: &RollReference, stretch: [f32; 3]) -> PipelineSettings {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        for (c, l) in [&mut s.levels.red, &mut s.levels.green, &mut s.levels.blue].into_iter().enumerate() {
            l.black = graduation::value(r.black[c], s.mode);
            l.white = l.black + (r.white[c] - r.black[c]) * graduation::span() * stretch[c];
        }
        s.roll_reference = Some(r.clone());
        s
    }

    fn over_green(s: &PipelineSettings) -> [f32; 3] {
        let w = s.levels.windows().map(|w| w.white - w.black);
        w.map(|v| v / w[1])
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|c| (a[c] - b[c]).abs() < 1e-3)
    }

    #[test]
    fn a_roll_laid_before_takes_todays_film_its_base_its_lights_and_the_hands_stretch_kept() {
        let lit = [0.5, 0.6, 0.65];
        for lights in [None, Some(lit)] {
            for stock in [None, Some("kodak-portra800"), Some("kodak-gold200")] {
                let film = StockReference::laid_roll(stock, false).unwrap().spans();
                let proportions = film.map(|v| v / film[1]);
                let r = RollReference { stock: stock.map(str::to_string), ..stood(FORMER, Whites::Film, lights) };
                let was = photo(&r, [1.0; 3]);
                let now = caught_up(ONE_FILM_VERSION - 1, was.clone());
                let on = now.roll_reference.clone().unwrap();
                assert!(near(over_green(&now), proportions), "{stock:?}: {:?}", over_green(&now));
                assert_eq!((on.film, on.black, on.base, on.lights, on.id), (Some(film), r.black, r.base, r.lights, r.id));
                assert_eq!(now.levels.windows().map(|w| w.black), was.levels.windows().map(|w| w.black), "the base stays");
                // Twins: before, the windows stood on the former film; a photo of this format stays as stored.
                assert!(!near(over_green(&was), proportions));
                assert_eq!(caught_up(ONE_FILM_VERSION, was.clone()), was);
                // The hand's stretch rides on the new film as it rode on the former.
                let pulled = caught_up(ONE_FILM_VERSION - 1, photo(&r, [1.1, 1.0, 1.0]));
                assert!(near(over_green(&pulled), [proportions[0] * 1.1, 1.0, proportions[2]]), "{:?}", over_green(&pulled));
            }
        }
    }

    #[test]
    fn a_roll_named_gold_200_leaves_the_generic_film_for_its_own_and_no_other_stock_does() {
        let generic = StockReference::laid_roll(None, false).unwrap().spans();
        let moved = |stock: &str| {
            let r = RollReference { stock: Some(stock.into()), ..stood(generic, Whites::Film, Some([0.5, 0.6, 0.65])) };
            let was = photo(&r, [1.0; 3]);
            let now = caught_up(ONE_FILM_VERSION - 1, was.clone());
            (now != was).then(|| over_green(&now))
        };
        assert!(near(moved("kodak-gold200").unwrap(), [0.98, 1.0, 1.16]));
        // Twin: the stocks the generic film was judged on stay as stored.
        assert_eq!((moved("kodak-portra800"), moved("kodak-ultramax400")), (None, None));
    }

    #[test]
    fn a_roll_on_its_own_lights_keeps_its_picture_and_one_on_todays_film_moves_nothing() {
        let own = stood(FORMER, Whites::Extremes, Some([0.5, 0.6, 0.65]));
        let s = photo(&own, [1.0; 3]);
        let now = caught_up(ONE_FILM_VERSION - 1, s.clone());
        assert_eq!((now.levels, now.roll_reference.as_ref().unwrap().white), (s.levels, own.white));
        // Its film is today's all the same, for the day it is turned to it.
        let film = StockReference::laid_roll(None, false).unwrap().spans();
        assert_eq!(now.roll_reference.unwrap().film, Some(film));
        let current = photo(&stood(film, Whites::Film, Some([0.5, 0.6, 0.65])), [1.0; 3]);
        assert_eq!(caught_up(ONE_FILM_VERSION - 1, current.clone()), current);
        // Twin: black and white stands on its own film, which this step leaves.
        let silver = PipelineSettings { mode: ConversionMode::Monochrome, ..s };
        assert_eq!(caught_up(ONE_FILM_VERSION - 1, silver.clone()), silver);
    }

    #[test]
    fn the_other_decode_a_roll_keeps_takes_the_film_too() {
        let kept = RollReference { camera_channels: true, ..stood(FORMER, Whites::Film, None) };
        let r = RollReference { kept: Some(Box::new(kept)), ..stood(FORMER, Whites::Film, None) };
        let on = caught_up(ONE_FILM_VERSION - 1, photo(&r, [1.0; 3])).roll_reference.unwrap();
        let other = on.kept.as_deref().unwrap();
        assert!(other.camera_channels && other.film == on.film && near(spans(&other), spans(&on)));
        // Twin: the reference it kept stood elsewhere.
        assert_ne!(other.film, Some(FORMER));
    }
}
