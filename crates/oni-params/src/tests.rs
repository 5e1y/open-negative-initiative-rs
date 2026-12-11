use super::*;
use oni_settings::ConversionMode;

#[test]
fn every_parameter_has_its_own_key() {
    let mut ids: Vec<&str> = all().iter().map(|p| p.id).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n, "a key named twice");
    // Twin: the same list with one key doubled would fail.
    let mut doubled: Vec<&str> = all().iter().map(|p| p.id).chain(std::iter::once(all()[0].id)).collect();
    doubled.sort();
    doubled.dedup();
    assert_ne!(doubled.len(), n + 1);
}

#[test]
fn every_slider_rests_inside_its_travel() {
    let s = PipelineSettings::rest(ConversionMode::default(), true);
    for p in all() {
        let (Some(k), Some(rest)) = (p.slider(), p.rest(&s, Modes::OFF)) else { continue };
        let (low, high) = k.travel(&s);
        assert!(rest >= low - 1e-6 && rest <= high + 1e-6, "{} rests at {rest} outside {low}..{high}", p.id);
    }
}

#[test]
fn a_track_lays_back_the_value_it_shows() {
    let s = PipelineSettings::rest(ConversionMode::default(), true);
    for p in all() {
        let Some(k) = p.slider().filter(|k| k.levels(&s).is_none()) else { continue };
        let v = k.knob.get(&s);
        let back = k.at(&s, k.position(&s, v));
        assert!((back - v).abs() < 1e-4, "{} laid {v} back as {back}", p.id);
    }
    // Twin: an inverted track read as an upright one lands elsewhere.
    let black = get("lighting.black").and_then(Param::slider).expect("Black point");
    let s2 = black.knob.set(&s, 0.1);
    assert!((black.at(&s2, 1.0 - black.position(&s2, 0.1)) - 0.1).abs() > 1e-3);
}

/// Eyes that see one balance kept for every photo, or none.
struct Held(Option<oni_core::balance::Outcome>);

impl Eyes for Held {
    fn balance(&self, _: &str, _: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        self.0.clone()
    }

    fn kept_balance(&self, _: &str, _: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        self.0.clone()
    }

    fn white_point(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        None
    }

    fn kept_white(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        None
    }
}

/// Settings' modes are one for the process: a check that lays them holds this while it reads them.
static MODES: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn a_photo_never_balanced_opens_on_settings_choice_laid_by_that_choice_alone() {
    use oni_core::balance::{Auto, Outcome};
    let _modes = MODES.lock().unwrap_or_else(|e| e.into_inner());
    Modes { white: false, balance: Some(Auto::Soft) }.make_current();
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    let read = Held(Some(Outcome { reference: None, filters: [0.2, 0.0, -0.3] }));
    let balances: Vec<&dyn Automation> = automations().filter(|a| a.id().starts_with("balance.")).collect();
    assert_eq!(balances.len(), 5);
    let laid: Vec<(&str, PipelineSettings)> = balances
        .iter()
        .filter_map(|a| match a.opening(&read, "photo", &s) {
            Opening::Lays(next) => Some((a.id(), next)),
            _ => None,
        })
        .collect();
    assert_eq!(laid.len(), 1, "one choice opens the photo");
    assert_eq!(laid[0].0, "balance.soft");
    assert_eq!(laid[0].1.auto_balance_mode(), Some(Auto::Soft));
    assert_ne!(laid[0].1.print.filters(), [0.0; 3], "the reading kept is laid");
    let soft = balances.iter().find(|a| a.id() == "balance.soft").expect("Soft");
    assert_eq!(soft.opening(&Held(None), "photo", &s), Opening::Reads, "nothing kept: it waits on a reading");
    // Twin: a photo the hand balanced opens as it is kept.
    let mut hand = s.clone();
    hand.print.set_filters([0.1, 0.0, 0.0]);
    assert!(balances.iter().all(|a| a.opening(&read, "photo", &hand) == Opening::Stays));
}

/// Eyes that keep one White point for every photo, or none.
struct White(Option<f32>);

impl Eyes for White {
    fn balance(&self, _: &str, _: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        None
    }

    fn kept_balance(&self, _: &str, _: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        None
    }

    fn white_point(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        self.0
    }

    fn kept_white(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        self.0
    }
}

/// A negative opens waiting on its White point while none is kept, then stays as it is, the reading laid by no opening;
/// twins, a digital photo and Auto White Point off wait on none.
#[test]
fn a_photo_opens_reading_its_white_point_and_lays_none() {
    let white = crate::automation::WhitePoint;
    let negative = PipelineSettings::rest(ConversionMode::Negative, true);
    let _modes = MODES.lock().unwrap_or_else(|e| e.into_inner());
    oni_core::auto::Modes { white: true, balance: None }.make_current();
    assert_eq!(white.opening(&White(None), "photo", &negative), Opening::Reads);
    assert_eq!(white.opening(&White(Some(0.2)), "photo", &negative), Opening::Stays);
    assert_eq!(white.opening(&White(None), "photo", &PipelineSettings::rest(ConversionMode::Digital, true)), Opening::Stays);
    oni_core::auto::Modes { white: false, balance: None }.make_current();
    assert_eq!(white.opening(&White(None), "photo", &negative), Opening::Stays);
}

/// Every block opening folded is one the panel lays; twin, a name no block carries is none of them.
#[test]
fn every_block_opening_folded_is_laid() {
    let laid: Vec<&str> = Tab::ALL.into_iter().flat_map(blocks).collect();
    assert!(FOLDED.iter().all(|b| laid.contains(b)), "{FOLDED:?} against {laid:?}");
    assert!(!laid.contains(&"More Colour Setting"));
}

#[test]
fn the_camera_matrix_switch_turns_and_its_block_rests_it() {
    let p = get("camera.matrix").unwrap();
    let w = p.switch().unwrap();
    let film = PipelineSettings::rest(ConversionMode::default(), true);
    assert!(!(w.on)(&film) && !p.moved(&film, Modes::current()), "a film's RAW rests in its camera's channels");
    let turned = (w.set)(&film, true);
    assert!((w.on)(&turned) && p.moved(&turned, Modes::current()));
    let rested = crate::rest::block(Tab::Roll, p.block, Prefs::default(), &Held(None), "", &turned);
    assert_eq!(rested.camera_channels, film.camera_channels, "the block's reset lays it back");
    // Twin: a digital photo rests on the matrix, so the same turn back is a move there.
    let digital = PipelineSettings::rest(ConversionMode::Digital, true);
    assert!((w.on)(&digital) && p.moved(&(w.set)(&digital, false), Modes::current()));
    assert!(!(p.shown)(&PipelineSettings::rest(ConversionMode::default(), false), Prefs::default()), "no mosaic, no matrix");
}

#[test]
fn a_file_naming_no_profile_is_read_as_the_encoding_chosen_and_its_block_rests_on_srgb() {
    let p = get("scan.encoding").unwrap();
    let c = p.choice().unwrap();
    let s = PipelineSettings::rest(ConversionMode::default(), false);
    let (declared, colour, grey) = (Prefs::default(), Prefs { undeclared: Some(false), ..Prefs::default() }, Prefs { undeclared: Some(true), ..Prefs::default() });
    assert!(!(p.shown)(&s, declared) && (p.shown)(&s, colour), "offered only where the file names no profile");
    assert_eq!(((c.options)(&s, colour).len(), (c.options)(&s, grey).len()), (3, 2), "a grey file has no primaries to read as Display P3");
    let linear = (c.choose)(&s, Some("linear"));
    assert_eq!(linear.source_encoding, Some(oni_settings::SourceEncoding::Linear));
    assert!(p.moved(&linear, Modes::current()) && !p.moved(&s, Modes::current()), "sRGB is its rest");
    let rested = crate::rest::block(Tab::Roll, p.block, colour, &Held(None), "", &linear);
    assert_eq!(rested.source_encoding, None, "the block's reset reads it as sRGB again");
    // Twin: sRGB chosen writes no encoding, as it lays nothing.
    assert_eq!((c.choose)(&linear, None).source_encoding, None);
}

#[test]
fn the_icc_gains_are_offered_only_while_the_picture_is_proofed_on_a_paper() {
    let s = PipelineSettings::rest(ConversionMode::default(), true);
    let (screen, paper) = (Prefs::default(), Prefs { proofing_paper: true, ..Prefs::default() });
    let gains: Vec<_> = all().iter().filter(|p| p.block == "ICC Profile Correction").collect();
    assert_eq!(gains.len(), 3, "red, green and blue");
    assert!(gains.iter().all(|p| (p.shown)(&s, paper)), "proofed on a paper, the three gains show");
    // Twin: on a screen's space the gains act on nothing, so the block shows none of them.
    assert!(gains.iter().all(|p| !(p.shown)(&s, screen)));
}
