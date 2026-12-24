use super::*;

/// Every shipped stock's reference lies on the windows a negative's scan is read through, and its place in the catalogue
/// is its own precise stock, of its name and on its dyes; no reversal film ships one, its slides' stocks kept.
#[test]
fn a_stocks_reference_lies_on_its_reading_window_and_names_its_dyes() {
    for stock in VirtualStock::all() {
        let r = stock.reference();
        let levels = stock.levels();
        assert!(!stock.entry().reversal, "{stock:?}: a reversal film's virtual film ships no more");
        assert_eq!(levels.green.black, graduation::value(r.black[1], ConversionMode::Negative));
        assert!(levels.windows().iter().all(|w| w.white > w.black), "{stock:?}: {levels:?}");
        let kind = crate::film::film_stock(Some(stock.catalogue_id())).expect("in the catalogue");
        assert!(!kind.line && kind.offered != stock.entry().neutral, "{stock:?}: a precise stock a roll's picker lists, never its line; no roll is shot on a neutral film");
        assert_eq!(kind.display_name, stock.name(), "{stock:?}");
        if stock.is_silver() || stock.entry().neutral {
            // Silver and a neutral film are neutral: each rests on the generic set.
            assert_eq!((crate::dyes::dye_set(kind.id), stock.dye_set()), (None, DyeSet::of("generic-c41")), "{stock:?}");
            assert!(r.stops == [0.0; 3] && r.black.iter().chain(&r.white).all(|v| *v == r.black[0] || *v == r.white[0]), "{stock:?}: a neutral reference");
        } else {
            assert_eq!(crate::dyes::dye_set(kind.id), Some(stock.dye_set()), "{stock:?}");
            assert!(stock.entry().borrowed || stock.key().starts_with(stock.dye_set().key()), "{stock:?} develops its own dyes");
        }
    }
    // A slide roll still names its stock, shot on no virtual film.
    for id in ["fujifilm-velvia50", "fujifilm-velvia100", "fujifilm-provia100", "kodak-ektachrome"] {
        let kind = crate::film::film_stock(Some(id)).expect("a slide roll's stock");
        assert!(kind.kind == crate::film::FilmType::ColourSlide && kind.film.is_none() && kind.offered, "{id}: {kind:?}");
    }
    let silver = VirtualStock::all().iter().filter(|s| s.is_silver()).count();
    assert_eq!(silver, 28, "every black and white film profiled");
    // Twin: a colour stock is no silver one, and its layers' whites part.
    let portra = VirtualStock::of("kodak-portra-800").reference();
    assert!(!VirtualStock::of("kodak-portra-800").is_silver() && portra.white[0] != portra.white[2]);
    assert!(VirtualStock::all().contains(&VirtualStock::default()), "Portra 800, which a digital photo opens on, is listed");
    let r = VirtualStock::of("kodak-portra-800").reference();
    // Twin: read on a slide's axis the same shares land elsewhere.
    assert_ne!(r.levels().green.black, graduation::value(r.black[1], ConversionMode::Positive));
}

/// A tungsten stock is balanced warmer than a daylight one, at about 2800 K.
#[test]
fn a_tungsten_stock_stands_at_its_lamp_and_a_daylight_one_at_d55() {
    let kelvin = |s: VirtualStock| s.white().unwrap().kelvin;
    assert!((kelvin(VirtualStock::of("kodak-portra-800")) - 5500.0).abs() < 60.0, "{}", kelvin(VirtualStock::of("kodak-portra-800")));
    for stock in ["kodak-vision3-200t", "kodak-vision3-500t", "fujifilm-160nl"].map(VirtualStock::of) {
        assert_eq!(stock.balance(), Balance::Tungsten);
        assert!((2700.0..2900.0).contains(&kelvin(stock)), "{stock:?}: {}", kelvin(stock));
    }
    // Twin: a daylight cine stock stands at D55.
    assert_eq!(VirtualStock::of("kodak-vision3-250d").white(), VirtualStock::of("kodak-portra-800").white());
}

#[test]
fn a_film_missing_its_exposure_reads_at_the_films_speed_and_a_stock_by_its_key() {
    let f: VirtualFilm = serde_json::from_str(r#"{"stock":"kodak-portra-800"}"#).unwrap();
    assert_eq!(f, VirtualFilm::default());
    for stock in VirtualStock::all() {
        let key = serde_json::to_string(&stock).unwrap();
        assert_eq!(serde_json::from_str::<VirtualStock>(&key).unwrap(), stock);
    }
    let gold: VirtualFilm = serde_json::from_str(r#"{"stock":"kodak-gold-200","exposure":0.5}"#).unwrap();
    assert_eq!((gold.stock, gold.exposure), (VirtualStock::of("kodak-gold-200"), 0.5));
    let push: VirtualFilm = serde_json::from_str(r#"{"stock":"kodak-portra-800-push-2-datasheet"}"#).unwrap();
    assert_eq!(push.stock, VirtualStock::of("kodak-portra-800-push-2"), "a data-sheet twin's key reads as its stock's");
    // Twin: an unknown stock is kept as stored, never read as another.
    let lost: VirtualFilm = serde_json::from_str(r#"{"stock":"kodak-gold-900"}"#).unwrap();
    assert_eq!((lost.stock.key(), lost.stock.is_known()), ("kodak-gold-900", false));
    let twin: VirtualFilm = serde_json::from_str(r#"{"stock":"fujifilm-pro-800-datasheet"}"#).unwrap();
    assert!(!twin.stock.is_known(), "a twin's key only where the stock had one");
}

#[test]
fn picking_a_film_lays_its_effects_and_preparing_keeps_the_photos() {
    use crate::PipelineSettings;
    let stock = VirtualStock::of("kodak-portra-800");
    let rests = stock.effects();
    let mut photo = PipelineSettings::rest(ConversionMode::Digital, true);
    (photo.grain.size, photo.halation.amount) = (40.0, 0.2);
    let picked = photo.picking(stock);
    assert_eq!((picked.halation, picked.bloom, picked.grain), (rests.halation, rests.bloom, rests.grain));
    assert_eq!((picked.gains, picked.levels), (photo.on_stock(stock).gains, photo.on_stock(stock).levels), "its reference as Prepare lays it");
    // Twin: Prepare places the film's reference and keeps the photo's own effects.
    let prepared = photo.on_stock(stock);
    assert_eq!((prepared.grain.size, prepared.halation.amount), (40.0, 0.2));
}

/// The generic colour negative's reference is the mean of its set's films: each figure inside their spread, its spans
/// rising from red to blue as a C-41 film's slopes do.
#[test]
fn the_generic_colour_reference_is_its_sets_mean() {
    let generic = StockReference::generic_colour().expect("the generic set ships");
    let span = [0, 1, 2].map(|c| generic.white[c] - generic.black[c]);
    for (c, want) in [0.345f32, 0.364, 0.398].into_iter().enumerate() {
        assert!((span[c] - want).abs() < 0.005, "channel {c}: span {} for {want}", span[c]);
    }
    let catalogue = crate::stocks::current();
    let crate::stocks::DyeSource::Mean(sets) = &catalogue.dye_set(DyeSet::default()).unwrap().source else { panic!("a mean set") };
    let films: Vec<StockReference> =
        sets.iter().filter_map(|set| catalogue.virtuals().iter().find(|v| v.dyes == *set).map(|v| v.reference)).collect();
    assert!(films.len() > 1);
    for c in 0..3 {
        let (low, high) = films.iter().fold((f32::MAX, f32::MIN), |(l, h), f| (l.min(f.white[c]), h.max(f.white[c])));
        assert!((low..=high).contains(&generic.white[c]), "channel {c}");
    }
    // Twin: one film of the set is not the mean.
    assert!(films.iter().any(|f| (0..3).any(|c| (f.white[c] - f.black[c] - span[c]).abs() > 0.005)));
}
