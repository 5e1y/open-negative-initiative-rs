//! A black and white paper prints a black and white photo alone: a hand's pick, a paste, a roll's copy, a mode or a film
//! changed never leaves one on a colour photo, which keeps its own paper or takes its mode's rest. Each has a twin.

use oni_settings::settings::{look_settings, roll_settings};
use oni_settings::{ConversionMode, PaperStock, PipelineSettings, VirtualStock};
use std::collections::BTreeSet;

const GRADE: PaperStock = PaperStock::of("ilford-multigrade-fb-classic-3");
const ENDURA: PaperStock = PaperStock::of("kodak-endura-premier");

fn on(mode: ConversionMode, paper: Option<PaperStock>) -> PipelineSettings {
    PipelineSettings { print_paper: paper, ..PipelineSettings::rest(mode, true) }
}

/// A digital photo shot on `film`, printed on `paper`.
fn shot(film: &'static str, paper: PaperStock) -> PipelineSettings {
    PipelineSettings { print_paper: Some(paper), ..PipelineSettings::rest(ConversionMode::Digital, true).picking(VirtualStock::of(film)) }
}

#[test]
fn the_grades_are_black_and_white_papers_and_nothing_else_is() {
    let silver: Vec<&str> = PaperStock::all().into_iter().filter(|p| p.is_silver()).map(|p| p.key()).collect();
    let grades: Vec<String> = ["00", "0", "1", "2", "3", "4", "5"].iter().map(|g| format!("ilford-multigrade-fb-classic-{g}")).collect();
    assert_eq!(silver, grades, "the seven grades, softest first in the catalogue's order");
    // Twin: a colour paper, a tone and a key no file defines are none.
    assert!(!ENDURA.is_silver() && !PaperStock::ONI_DEFAULT.is_silver() && !PaperStock::of("ilford-multigrade-fb-classic-6").is_silver());
}

#[test]
fn a_hand_picks_a_black_and_white_paper_on_a_black_and_white_photo_alone() {
    let mono = on(ConversionMode::Monochrome, Some(PaperStock::ONI_DEFAULT));
    assert_eq!(mono.on_paper(Some(GRADE)).print_paper, Some(GRADE));
    let colour = on(ConversionMode::Negative, Some(PaperStock::ONI_DEFAULT));
    assert_eq!(colour.on_paper(Some(GRADE)), colour, "a colour photo writes nothing");
    let hp5 = shot("ilford-hp5-plus", PaperStock::ONI_DEFAULT);
    assert!(hp5.is_monochrome() && hp5.on_paper(Some(GRADE)).print_paper == Some(GRADE), "a digital photo on black and white film is one");
    // Twin: a colour paper prints the colour photo.
    assert_eq!(colour.on_paper(Some(ENDURA)).print_paper, Some(ENDURA));
}

#[test]
fn a_paste_lays_a_black_and_white_paper_on_a_black_and_white_photo_alone() {
    let mut donor = on(ConversionMode::Monochrome, Some(GRADE));
    donor.print.exposure = 0.7;
    for (target, kept) in [(on(ConversionMode::Negative, Some(ENDURA)), Some(ENDURA)), (on(ConversionMode::Negative, None), None), (on(ConversionMode::Positive, None), None)] {
        let pasted = look_settings::copied(&donor, &target);
        assert_eq!((pasted.print_paper, pasted.print.exposure), (kept, 0.7), "{:?}: its own paper kept, the rest of the look laid", target.mode);
    }
    for target in [on(ConversionMode::Monochrome, Some(ENDURA)), shot("ilford-hp5-plus", ENDURA)] {
        assert_eq!(look_settings::copied(&donor, &target).print_paper, Some(GRADE), "{:?}: a black and white photo takes it", target.mode);
    }
    // Twin: a colour paper pasted onto a colour photo is laid.
    let colour = on(ConversionMode::Negative, Some(ENDURA));
    assert_eq!(look_settings::copied(&on(ConversionMode::Negative, Some(PaperStock::ONI_DEFAULT)), &colour).print_paper, Some(PaperStock::ONI_DEFAULT));
}

#[test]
fn a_photo_turned_to_colour_leaves_its_black_and_white_paper_for_its_modes_rest() {
    let mono = on(ConversionMode::Monochrome, Some(GRADE));
    for mode in [ConversionMode::Negative, ConversionMode::Positive, ConversionMode::Digital] {
        let carried = mono.carried(mode);
        assert_eq!(carried.print_paper, PipelineSettings::rest(mode, true).print_paper, "{mode:?}");
    }
    // A digital photo's film from black and white to colour, alike; from one black and white film to another it stays.
    assert_eq!(shot("ilford-hp5-plus", GRADE).picking(VirtualStock::of("kodak-portra-400")).print_paper, Some(PaperStock::ONI_DEFAULT));
    assert_eq!(shot("ilford-hp5-plus", GRADE).picking(VirtualStock::of("ilford-fp4-plus")).print_paper, Some(GRADE));
    // Twin: a colour paper the hand chose on the black and white photo stays as it turns to colour.
    assert_eq!(on(ConversionMode::Monochrome, Some(ENDURA)).carried(ConversionMode::Negative).print_paper, Some(ENDURA));
}

#[test]
fn a_rolls_copy_never_lays_a_black_and_white_paper_on_a_colour_photo() {
    let modes: BTreeSet<roll_settings::Field> = [roll_settings::Field::Mode].into_iter().collect();
    let (donor, target) = (shot("kodak-portra-400", ENDURA), shot("ilford-hp5-plus", GRADE));
    let copied = roll_settings::copied(&modes, &donor, &target);
    assert!(!copied.is_monochrome() && copied.print_paper == Some(PaperStock::ONI_DEFAULT), "{:?}", copied.print_paper);
    // Twin: a copy of no field leaves the photo on its film and its grade.
    assert_eq!(roll_settings::copied(&BTreeSet::new(), &donor, &target).print_paper, Some(GRADE));
}
