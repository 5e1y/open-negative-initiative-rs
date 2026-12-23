//! A roll laid before its reference kept its stock names none, so it stands on the generic film whatever its folder's
//! marker says it is: it takes that name, and its film's own proportions with it.

use super::chain::NAMED_FILM_VERSION;
use super::one_film;
use crate::frame::RollReference;
use crate::{ConversionMode, PipelineSettings, sidecar};
use std::path::Path;

/// `settings` of format `from`, their reference on the stock the roll of `original`'s sidecar names. A single photo's
/// sidecar lies in no roll's folder, so one left unnamed stays so.
pub fn marked(from: i64, mut settings: PipelineSettings, original: &Path) -> PipelineSettings {
    let negative = matches!(settings.mode, ConversionMode::Negative | ConversionMode::Monochrome);
    let unnamed = settings.roll_reference.as_ref().is_some_and(|r| r.stock.is_none());
    if from >= NAMED_FILM_VERSION || !negative || !unnamed {
        return settings;
    }
    let marker = sidecar::url_for(original).parent().and_then(crate::film::roll_folder::roll).and_then(|r| r.stock);
    let Some(stock) = marker.or_else(|| settings.film.as_ref().and_then(|f| f.stock.clone())) else { return settings };
    settings.roll_reference = settings.roll_reference.map(|r| named(r, &stock));
    one_film::today(settings)
}

/// `r`, and the other decode it keeps, naming `stock` where they name none.
fn named(r: RollReference, stock: &str) -> RollReference {
    let kept = r.kept.map(|k| Box::new(named(*k, stock)));
    RollReference { stock: r.stock.or_else(|| Some(stock.to_string())), kept, ..r }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axis::graduation;
    use crate::film::{Film, roll_folder};
    use crate::frame::{Lights, Whites};
    use crate::span::placed;
    use crate::virtual_film::StockReference;
    use oni_fixtures::scratch;

    /// A film scan of a roll laid on the generic film with its gains, its reference naming `stock`.
    fn photo(stock: Option<&str>, whites: Whites) -> PipelineSettings {
        let film = StockReference::laid_roll(None, false).map(|g| g.spans());
        let black = [0.23374212, 0.2104366, 0.22643371];
        let lights = Some(Lights::At([0.5287251, 0.52708894, 0.48440582]));
        let r = placed(RollReference { stops: [-1.3307241, 0.0, 0.8421156], black, base: Some(black), film, whites, lights, generic: true, stock: stock.map(str::to_string), ..Default::default() });
        let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
        for (c, l) in [&mut s.levels.red, &mut s.levels.green, &mut s.levels.blue].into_iter().enumerate() {
            l.black = graduation::value(r.black[c], s.mode);
            l.white = graduation::value(r.white[c], s.mode);
        }
        s.roll_reference = Some(r);
        s
    }

    fn over_green(s: &PipelineSettings) -> [f32; 2] {
        let w = s.levels.windows().map(|w| w.white - w.black);
        [w[0] / w[1], w[2] / w[1]]
    }

    #[test]
    fn a_roll_whose_reference_names_no_stock_takes_its_folders_and_that_films_proportions() {
        let dir = scratch("named-film");
        roll_folder::set_roll(Some(&Film { stock: Some("kodak-gold200".into()), ..Film::new("Roll") }), &dir).unwrap();
        let (scan, older) = (dir.join("raw0001.tif"), NAMED_FILM_VERSION - 1);
        let was = photo(None, Whites::Film);
        let now = marked(older, was.clone(), &scan);
        let r = now.roll_reference.clone().unwrap();
        let near = |[red, blue]: [f32; 2]| (red - 0.98).abs() < 1e-3 && (blue - 1.16).abs() < 1e-3;
        assert!(r.stock.as_deref() == Some("kodak-gold200") && near(over_green(&now)), "{:?}", over_green(&now));
        assert_eq!((r.black, r.base, r.lights), { let w = was.roll_reference.clone().unwrap(); (w.black, w.base, w.lights) });
        // Twins: unnamed it stood on the generic film; this format, and a reference naming its stock, stay as stored.
        assert!(!near(over_green(&was)));
        assert_eq!(marked(NAMED_FILM_VERSION, was.clone(), &scan), was);
        let portra = photo(Some("kodak-portra800"), Whites::Film);
        assert_eq!(marked(older, portra.clone(), &scan), portra);
        // On its extremes it is named, its picture kept.
        let own = photo(None, Whites::Extremes);
        let now = marked(older, own.clone(), &scan);
        assert_eq!((now.levels, now.roll_reference.unwrap().stock.as_deref()), (own.levels, Some("kodak-gold200")));
        // Twin: a folder naming no roll names nothing.
        let bare = scratch("named-film-bare");
        assert_eq!(marked(older, was.clone(), &bare.join("raw0001.tif")), was);
        for dir in [dir, bare] {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
