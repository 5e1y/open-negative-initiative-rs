//! Format 97 keeps a reference's film spans, the lights read and which its whites stand on: an older one's choice is read off
//! its whites, a photo on the picked black alone takes its film's, and a measuring window nobody drew goes.

use super::chain::WHITES_VERSION;
use crate::axis::graduation;
use crate::cg::Rect;
use crate::frame::{Lights, RollReference, Whites};
use crate::geometry::relative;
use crate::virtual_film::StockReference;
use crate::{ConversionMode, PipelineSettings};
use serde::Deserialize;
use serde_json::Value;

/// How far two spans may part and be one: a stored share's rounding, far under a grey level.
const SAME: f32 = 1e-3;

/// The spans a colour roll stood on before format 98, its film's own where the stock kept its sheet's: what a stored
/// reference's whites are told by, and no roll is laid on.
const FORMER: [f32; 3] = [0.34538358, 0.36402142, 0.39840227];
const FORMER_SHEETS: [(&str, [f32; 3]); 2] =
    [("kodak-gold200", [0.34478176, 0.36576688, 0.38820773]), ("kodak-portra800", [0.3257658, 0.35399245, 0.38230984])];

/// The film a roll on `stock` stood on, `silver` or colour.
fn former(stock: Option<&str>, silver: bool) -> Option<[f32; 3]> {
    if silver {
        return StockReference::generic_silver().map(|g| g.spans());
    }
    let key = stock.and_then(|k| crate::stocks::current().film(k).map(|f| f.id));
    Some(FORMER_SHEETS.iter().find(|(k, _)| Some(*k) == key).map_or(FORMER, |(_, spans)| *spans))
}

/// What a stored reference and those it keeps said of the picked black alone, a field this format has no more.
#[derive(Default, Deserialize)]
struct Stood {
    #[serde(default)]
    plain: bool,
    #[serde(default)]
    kept: Option<Box<Stood>>,
}

/// `settings` of `version` in this format, `raw` its stored object.
pub fn caught_up(version: i64, mut settings: PipelineSettings, raw: Option<&Value>) -> PipelineSettings {
    let negative = matches!(settings.mode, ConversionMode::Negative | ConversionMode::Monochrome);
    if version >= WHITES_VERSION || !negative {
        return settings;
    }
    let Some(stored) = settings.roll_reference.take() else { return settings };
    if stored.generic && settings.geometry.measure_window.is_some_and(|w| relative(w, settings.geometry.crop) == Rect::UNIT) {
        settings.geometry.measure_window = None;
    }
    let silver = settings.mode == ConversionMode::Monochrome;
    let stood: Stood = raw.and_then(|r| r.get("rollReference")).and_then(|r| Stood::deserialize(r).ok()).unwrap_or_default();
    // Each profile the roll kept, the one it stands on first.
    let (mut profiles, mut at, mut said) = (Vec::new(), Some(stored), Some(&stood));
    while let Some(mut r) = at {
        at = r.kept.take().map(|k| *k);
        profiles.push((r, said.is_some_and(|s| s.plain)));
        said = said.and_then(|s| s.kept.as_deref());
    }
    let (stands, plain) = profiles.remove(0);
    let others: Vec<RollReference> = profiles.into_iter().filter(|(_, plain)| !plain).map(|(r, _)| filmed(r, silver)).collect();
    let mut on = if plain { off_plain(&mut settings, stands, &others, silver) } else { filmed(stands, silver) };
    // The roll measured on the same decode gives its lights; the other decode's stays beside it.
    if let Some(measured) = others.iter().find(|r| !r.generic && r.camera_channels == on.camera_channels && r.stops == on.stops) {
        on.lights = on.lights.or(measured.lights);
    }
    on.kept = others.into_iter().find(|r| r.camera_channels != on.camera_channels).map(Box::new);
    settings.roll_reference = Some(on);
    settings
}

/// `r` with its film's spans, its lights where its frames were measured, and the choice its whites show.
fn filmed(r: RollReference, silver: bool) -> RollReference {
    let Some(film) = former(r.stock.as_deref(), silver) else { return r };
    let own = spans(&r);
    let on_film = (0..3).all(|c| (own[c] * film[1] - film[c] * own[1]).abs() < SAME * own[1] * film[1]);
    let whites = if on_film { Whites::Film } else { Whites::Extremes };
    // A photo's own lights, read again at its next pick, are no part of an older reference laid with no roll read.
    let lights = (!r.generic).then_some(Lights::At(r.white));
    RollReference { whites, film: Some(film), lights, ..r }
}

pub(super) fn spans(r: &RollReference) -> [f32; 3] {
    [0, 1, 2].map(|c| r.white[c] - r.black[c])
}

/// The picked black alone laid on its film, the spans last laid there where it kept them; each window moves with it, the
/// hand's stretch kept, its pick and its black where they were.
fn off_plain(settings: &mut PipelineSettings, stands: RollReference, others: &[RollReference], silver: bool) -> RollReference {
    let was = spans(&stands);
    let film = filmed(RollReference { white: stands.black, ..stands.clone() }, silver);
    let laid = others.iter().find(|r| r.generic && r.whites == Whites::Film).map(spans).or(film.film).unwrap_or(was);
    let white = [0, 1, 2].map(|c| (film.black[c] + laid[c]).min(1.0));
    let on = RollReference { white, whites: Whites::Film, ..film };
    widened(settings, was, spans(&on));
    on
}

/// Each window of `settings` from a reference's spans `was` to its spans `now`: its black where it was, the hand's stretch kept.
pub(super) fn widened(settings: &mut PipelineSettings, was: [f32; 3], now: [f32; 3]) {
    let windows = [&mut settings.levels.red, &mut settings.levels.green, &mut settings.levels.blue];
    for (c, window) in windows.into_iter().enumerate() {
        let stretch = (window.white - window.black) / (was[c] * graduation::span()).max(f32::EPSILON);
        window.set_white(window.black + now[c] * graduation::span() * stretch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cg::Rect;
    use serde_json::json;

    const PICKED: [f32; 3] = [0.2, 0.25, 0.3];

    fn generic(film: [f32; 3]) -> RollReference {
        RollReference { black: PICKED, white: [0, 1, 2].map(|c| PICKED[c] + film[c]), base: Some(PICKED), generic: true, ..Default::default() }
    }

    /// A photo standing on `r`, as format 96 stored it: its windows on the reference, `plain` said of it where it was.
    fn stored(r: &RollReference, plain: bool) -> (PipelineSettings, Value) {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        for (c, l) in [&mut s.levels.red, &mut s.levels.green, &mut s.levels.blue].into_iter().enumerate() {
            (l.black, l.white) = (graduation::value(r.black[c], s.mode), graduation::value(r.white[c], s.mode));
        }
        s.roll_reference = Some(r.clone());
        (s, json!({ "rollReference": { "plain": plain } }))
    }

    fn widths(s: &PipelineSettings) -> [f32; 3] {
        s.levels.windows().map(|w| (w.white - w.black) / graduation::span())
    }

    #[test]
    fn an_older_reference_reads_its_choice_off_its_whites_and_no_picture_moves() {
        let film = FORMER;
        let fitted = generic(film.map(|s| s * 0.8));
        let own = generic([0.2, 0.31, 0.27]);
        let measured = RollReference { generic: false, ..own.clone() };
        for (r, whites, lights) in [(&fitted, Whites::Film, None), (&own, Whites::Extremes, None), (&measured, Whites::Extremes, Some(Lights::At(measured.white)))] {
            let (s, raw) = stored(r, false);
            let read = caught_up(WHITES_VERSION - 1, s.clone(), Some(&raw));
            let on = read.roll_reference.clone().unwrap();
            assert_eq!((on.whites, on.lights, on.film), (whites, lights, Some(film)));
            assert_eq!((read.levels, on.white), (s.levels, r.white), "the picture as it was");
            // Twin: the film a roll is laid on today is not the one it stood on.
            assert_ne!(StockReference::laid_roll(None, false).unwrap().spans(), film);
            // Twin: a photo of this format stays as stored.
            assert_eq!(caught_up(WHITES_VERSION, s.clone(), Some(&raw)), s);
        }
    }

    /// A roll laid on its stock's sheet reads as on its film, its picture as it was, though none is laid there today.
    #[test]
    fn an_older_roll_on_its_stock_s_sheet_stays_on_it() {
        for (stock, sheet) in FORMER_SHEETS {
            let (s, raw) = stored(&RollReference { stock: Some(stock.into()), ..generic(sheet) }, false);
            let read = caught_up(WHITES_VERSION - 1, s.clone(), Some(&raw));
            let on = read.roll_reference.unwrap();
            assert_eq!((on.whites, on.film, read.levels), (Whites::Film, Some(sheet), s.levels), "{stock}");
            // Twin: on the generic film's spans the same whites are another choice.
            assert_ne!(sheet, FORMER, "{stock}");
        }
    }

    #[test]
    fn a_photo_on_the_picked_black_alone_reads_on_its_film_its_pick_and_its_stretch_kept() {
        let film = FORMER;
        let mean = film.iter().sum::<f32>() / 3.0;
        let (mut s, raw) = stored(&generic([mean; 3]), true);
        let green = &mut s.levels.green;
        green.set_white(green.black + (green.white - green.black) * 0.5);
        let read = caught_up(WHITES_VERSION - 1, s.clone(), Some(&raw));
        let on = read.roll_reference.clone().unwrap();
        assert_eq!((on.whites, on.base, on.black), (Whites::Film, Some(PICKED), PICKED));
        let wide = widths(&read);
        for (c, want) in [film[0], film[1] * 0.5, film[2]].into_iter().enumerate() {
            assert!((wide[c] - want).abs() < 1e-4, "channel {c}: {} for {want}", wide[c]);
        }
        assert_eq!(read.levels.windows().map(|w| w.black), s.levels.windows().map(|w| w.black), "the black stays");
        // Twin: the same reference not said to be plain is no film's, so its equal spans read as its own lights.
        let (s, raw) = stored(&generic([mean; 3]), false);
        assert_eq!(caught_up(WHITES_VERSION - 1, s, Some(&raw)).roll_reference.unwrap().whites, Whites::Extremes);
    }

    #[test]
    fn a_window_nobody_drew_goes_and_a_drawn_one_stays() {
        let window = |r: &RollReference, window: Rect| {
            let (mut s, raw) = stored(r, false);
            s.geometry.measure_window = Some(window);
            caught_up(WHITES_VERSION - 1, s, Some(&raw)).geometry.measure_window
        };
        let laid = generic([0.3; 3]);
        let drawn = Rect { x: 0.2, y: 0.2, width: 0.6, height: 0.6 };
        assert_eq!(window(&laid, Rect::UNIT), None);
        // Twins: a window drawn, and a measured roll's over the whole scan, were chosen.
        assert_eq!(window(&laid, drawn), Some(drawn));
        assert_eq!(window(&RollReference { generic: false, ..laid }, Rect::UNIT), Some(Rect::UNIT));
    }

    #[test]
    fn of_the_profiles_a_roll_kept_the_other_decode_s_stays_and_the_same_decode_s_gives_its_lights() {
        let film = FORMER;
        let measured = |channels: bool| RollReference { generic: false, camera_channels: channels, ..generic([0.2, 0.31, 0.27]) };
        let on = |kept: RollReference| {
            let (s, raw) = stored(&RollReference { kept: Some(Box::new(kept)), ..generic(film) }, false);
            caught_up(WHITES_VERSION - 1, s, Some(&raw)).roll_reference.unwrap()
        };
        let other = on(measured(true));
        assert_eq!((other.lights, other.kept.as_ref().map(|k| k.lights.is_some())), (None, Some(true)), "a RAW's own channels, beside the matrix");
        // Twin: on one decode the lights are this reference's own, and nothing stays beside it.
        let same = on(measured(false));
        assert_eq!((same.lights, same.kept), (Some(Lights::At(measured(false).white)), None));
    }
}
