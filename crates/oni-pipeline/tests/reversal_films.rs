//! The reversal films no build ships (`oni-settings/stocks/reversal/`), laid as a person's own files: each read as a
//! positive on its own derived reference, offered to a digital photo once laid, and a photo on one migrated on it.

mod common;

use oni_pipeline::{conversion, film};
use oni_render::cpu;
use oni_settings::migrate::{chain, reversal_unshipped, slide_on_chain};
use oni_settings::stocks::{Catalogue, shipped};
use oni_settings::{ConversionMode, PaperStock, PipelineSettings, VirtualStock};

fn reversal() -> Vec<VirtualStock> {
    common::with_reversal_films();
    VirtualStock::all().into_iter().filter(|k| k.entry().reversal).collect()
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|c| (a[c] - b[c]).abs() < 1e-5)
}

#[test]
fn a_reversal_films_slide_reads_as_a_positive_on_its_derived_reference() {
    let films = reversal();
    assert_eq!(films.len(), 4);
    for kind in films {
        let (derived, held) = (film::stock(kind).reference, kind.reference());
        assert!(close(derived.stops, held.stops) && close(derived.black, held.black) && close(derived.white, held.white), "{kind:?}: {derived:?} {held:?}");
        let s = PipelineSettings::rest(ConversionMode::Digital, true).on_stock(kind);
        assert!(s.reads_positive() && s.print_paper.is_none() && s.shows_inversion(), "{kind:?}: a slide, on ONI Flat");
        let printed = |s: &PipelineSettings, scene: f32| cpu::stage47(film::shot(kind, [scene, scene, scene, 1.0], 0.0), &conversion::stage47(s));
        let (black, grey, white) = (printed(&s, 0.0), printed(&s, film::GREY), printed(&s, film::saturation()));
        assert!((0..3).all(|c| black[c].abs() < 2e-3 && (white[c] - 1.0).abs() < 2e-3 && grey[c] > black[c] && grey[c] < white[c]), "{kind:?}: {black:?} {grey:?} {white:?}");
        // Twin: read as a negative's scan, the same slide prints turned over, its light darker than its shadow.
        let turned = PipelineSettings { virtual_film: None, ..s.clone() };
        assert!(printed(&turned, film::saturation())[1] < printed(&turned, 0.0)[1], "{kind:?}");
    }
}

#[test]
fn no_build_offers_a_reversal_film_to_a_digital_photo_and_its_laid_file_does() {
    let laid = reversal();
    let (files, canisters) = shipped();
    let (ships, _) = Catalogue::build(files, canisters);
    assert!(ships.virtuals().iter().all(|v| !v.reversal), "the build ships no reversal film's virtual film");
    // Twin: its file laid, a reversal film is offered and its slide's stock names it.
    assert!(laid.iter().all(|k| k.entry().offered()) && laid.contains(&VirtualStock::of("fujifilm-velvia-100")));
    let velvia = oni_settings::film::film_stock(Some("fujifilm-velvia100")).unwrap();
    assert_eq!((velvia.film, ships.film("fujifilm-velvia100").unwrap().film), (Some(VirtualStock::of("fujifilm-velvia-100")), None));
}

#[test]
fn a_photo_on_a_laid_reversal_film_migrates_onto_it_and_keeps_it() {
    reversal();
    let velvia = VirtualStock::of("fujifilm-velvia-100");
    let digital = PipelineSettings { print_paper: Some(PaperStock::ONI_DEFAULT), ..PipelineSettings::rest(ConversionMode::Digital, true) };
    let mut on_slide = PipelineSettings { print_paper: Some(PaperStock::ONI_DEFAULT), ..digital.picking(velvia) };
    on_slide.levels = PipelineSettings::rest(ConversionMode::Negative, true).levels;
    let read = slide_on_chain::caught_up(chain::SLIDE_ON_CHAIN_VERSION - 1, on_slide.clone());
    assert_eq!((read.print_paper, read.levels), (None, velvia.levels()), "a digital photo on a reversal film reads as a slide");
    // Its file laid, format 94 leaves it on its own film; twin: a negative keeps its paper.
    assert_eq!(reversal_unshipped::caught_up(chain::REVERSAL_UNSHIPPED_VERSION - 1, read.clone()), read);
    assert_eq!(slide_on_chain::caught_up(chain::SLIDE_ON_CHAIN_VERSION - 1, digital.clone()), digital);
}
