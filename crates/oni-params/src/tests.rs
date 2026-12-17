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

/// A digital photo's Lens Corrections open with its sliders in view; twin, Filtration still opens folded.
#[test]
fn lens_corrections_open_and_filtration_folds() {
    assert!(!FOLDED.contains(&"Lens Corrections"), "{FOLDED:?}");
    assert!(FOLDED.contains(&"Filtration"));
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

/// A photo on its automatic balance and White point stands where its blocks' resets lay it, so neither shows its Reset;
/// twins, the bare double-click rest reads it as moved, and a hand's move is off.
#[test]
fn a_photo_on_its_automatic_modes_stands_at_its_blocks_rests() {
    use oni_core::auto::Found;
    use oni_core::balance::Auto;
    let _modes = MODES.lock().unwrap_or_else(|e| e.into_inner());
    let modes = Modes { white: true, balance: Some(Auto::Soft) };
    modes.make_current();
    let mut kept = PipelineSettings::rest(ConversionMode::Negative, true);
    (kept.balance_filters, kept.auto_white_point) = (Some([0.2, 0.0, -0.3]), Some(0.9));
    let s = Found::kept(&kept, modes).laid(&kept);
    let prefs = Prefs::default();
    for block in ["Colour", "Lighting"] {
        assert!(!crate::rest::off(Tab::Colour, block, prefs, &s), "{block} stands at its reset's rest");
        let bare = in_block(Tab::Colour, block).any(|p| (p.shown)(&s, prefs) && p.slider().is_some_and(|k| (k.knob.get(&s) - k.rest.of(k.knob, &s, modes)).abs() > 1e-6));
        assert!(bare, "twin: {block} reads moved against its double click's rest");
    }
    let temperature = get("colour.temperature").and_then(Param::slider).expect("Temperature");
    let warmed = temperature.knob.set(&s, temperature.knob.get(&s) + 0.1);
    assert!(crate::rest::off(Tab::Colour, "Colour", prefs, &warmed), "twin: a hand's move stands off");
}

/// A flat-field mask laid is what the Flat-Field block's reset takes away, its amount at rest or not; a digital photo
/// shows no block, its pipe evening no copy stand's light.
#[test]
fn a_flat_field_mask_stands_off_its_block_and_a_digital_photo_shows_none() {
    let prefs = Prefs::default();
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    assert!(!crate::rest::off(Tab::Roll, "Flat-Field", prefs, &s));
    let mut masked = s.clone();
    masked.flat_field.custom = Some("lamp".into());
    assert!(crate::rest::off(Tab::Roll, "Flat-Field", prefs, &masked), "a mask laid shows the Reset");
    let digital = PipelineSettings::rest(ConversionMode::Digital, true);
    assert!(in_block(Tab::Roll, "Flat-Field").all(|p| !(p.shown)(&digital, prefs)));
    // Twin: a scan shows the block.
    assert!(in_block(Tab::Roll, "Flat-Field").any(|p| (p.shown)(&s, prefs)));
}

/// A shared C, M and Y move is told under Tint in the filters' stops, none under 0.005; a contact sheet leaves the
/// detail sliders idle; a digital photo's first tab names its source.
#[test]
fn what_the_panel_tells_and_leaves_idle() {
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    let told = get("colour.tint").and_then(|p| p.told).expect("Tint tells the shared move");
    let mut moved = s.clone();
    moved.print.set_filters([-1.0, -1.0, -1.0]);
    assert_eq!(told(&moved).as_deref(), Some("C, M and Y move the light by \u{2212}1.00 EV"));
    let mut slight = s.clone();
    slight.print.set_filters([0.004, 0.0, 0.0]);
    assert_eq!((told(&s), told(&slight)), (None, None), "twin: no shared move, none told");
    let mut sheet = s.clone();
    let tile = oni_settings::cg::Size { width: 32.0, height: 32.0 };
    sheet.sheet = Some(oni_settings::frame::ContactSheetGrid { columns: 3, rows: 1, frames: 3, tile, margin: 0.0, windows: None });
    let idle = |id: &str, s: &PipelineSettings| get(id).is_some_and(|p| (p.idle)(s));
    assert!(["sharpen.amount", "sharpen.radius", "sharpen.halo", "denoise.amount", "denoise.radius"].iter().all(|id| idle(id, &sheet)));
    assert!(!idle("sharpen.amount", &s) && !idle("texture.amount", &sheet), "twin: one frame, and Texture, stay live");
    let flat = ["flat.amount", "flat.temperature", "flat.tint"];
    let mut masked = s.clone();
    masked.flat_field = oni_settings::frame::FlatField { mask: oni_settings::frame::FlatFieldMask::Custom, custom: Some("rig".into()), ..Default::default() };
    let mut choosing = masked.clone();
    choosing.flat_field.custom = None;
    assert!(flat.iter().all(|id| idle(id, &s) && idle(id, &choosing)), "no mask laid, or one yet to choose: the flat-field's sliders idle");
    assert!(flat.iter().all(|id| !idle(id, &masked)), "twin: a mask laid takes them");
    assert_eq!((Tab::Roll.label_on(&PipelineSettings::rest(ConversionMode::Digital, true)), Tab::Roll.label_on(&s)), ("Source", "Roll"));
}

/// The Filtration gains and the lens fringes show their hues, a negative's gains each hue under the end its turned
/// label names; Exposure stays a level.
#[test]
fn filtration_and_fringe_tracks_show_the_hues_their_labels_name() {
    use crate::control::{Fill, Hue};
    let (negative, slide) = (PipelineSettings::rest(ConversionMode::Negative, true), PipelineSettings::rest(ConversionMode::Positive, true));
    let lit = |id: &str, s: &PipelineSettings| get(id).map(|p| p.lit_on(s)).expect(id);
    assert_eq!(lit("filtration.red", &negative), Fill::Bipolar(Hue::Red, Hue::Cyan), "on a negative, Red ↔ Cyan");
    assert_eq!(lit("filtration.blue", &negative), Fill::Bipolar(Hue::Blue, Hue::Yellow));
    // Twin: where the label does not turn, the hues do not either.
    assert_eq!(lit("filtration.red", &slide), Fill::Bipolar(Hue::Cyan, Hue::Red));
    assert_eq!(get("filtration.red").map(|p| p.label_on(&negative)), Some("Red ↔ Cyan"));
    assert_eq!(lit("filtration.temperature", &slide), Fill::Bipolar(Hue::Blue, Hue::Yellow), "Blue ↔ Amber");
    assert_eq!(lit("filtration.tint", &slide), Fill::Bipolar(Hue::Magenta, Hue::Green), "Magenta ↔ Green");
    let digital = PipelineSettings::rest(ConversionMode::Digital, true);
    assert_eq!(lit("lens.red", &digital), Fill::Bipolar(Hue::Cyan, Hue::Red), "no turned label, no swap");
    assert_eq!(lit("lens.blue", &digital), Fill::Bipolar(Hue::Yellow, Hue::Blue));
    assert_eq!(lit("lighting.exposure", &negative), Fill::Level, "twin: a tone slider keeps its level");
}

/// Tone and Straighten hold no Reset key, as each is a name the panel lays; every other block keeps one.
#[test]
fn the_blocks_holding_no_reset_are_blocks_the_panel_lays() {
    assert!(UNRESET.iter().all(|b| Tab::ALL.iter().any(|&t| blocks(t).contains(b))), "{UNRESET:?}");
    // Twin: a name no block carries is caught.
    assert!(!Tab::ALL.iter().any(|&t| blocks(t).contains(&"Tones")));
    assert!(!UNRESET.contains(&"Colour") && !UNRESET.contains(&"Lighting"));
}

/// What a hand lays on several frames is read off each one's own settings: a rest on its own rest, a choice and a
/// switch beside its own other values.
#[test]
fn a_rest_a_choice_and_a_switch_land_on_each_frame_s_own_settings() {
    use oni_core::knob::Knob;
    let on = |c: oni_core::Command, s: &PipelineSettings| match c {
        oni_core::Command::Each(each) => each.on("", s),
        _ => panic!("an edit read off each frame"),
    };
    let halation = get("film.halation").expect("Halation");
    let (digital, negative) = (PipelineSettings::rest(ConversionMode::Digital, true), PipelineSettings::rest(ConversionMode::Negative, true));
    let k = halation.slider().expect("a slider").knob;
    let (moved, scanned) = (k.set(&digital, 0.9), k.set(&negative, 0.9));
    let rest = |s: &PipelineSettings| halation.rest(s, Modes::OFF).expect("a rest");
    assert!((k.get(&on(halation.resting(Modes::OFF).unwrap(), &moved)) - rest(&moved)).abs() < 1e-6);
    assert!((k.get(&on(halation.resting(Modes::OFF).unwrap(), &scanned)) - rest(&scanned)).abs() < 1e-6);
    // Twin: the digital photo's rest laid as one value stands the negative off its own.
    assert!((rest(&moved) - rest(&scanned)).abs() > 0.1, "{} {}", rest(&moved), rest(&scanned));
    let paper = get("tone.paper").and_then(|p| p.choice()).expect("the paper menu");
    let exposed = Knob::Exposure.set(&negative, -0.4);
    let key = (paper.options)(&exposed, Prefs::default()).into_iter().filter_map(|e| e.key).find(|k| Some(*k) != (paper.chosen)(&exposed)).expect("another paper");
    let chose = on(paper.taken(Some(key)), &exposed);
    assert_eq!(((paper.chosen)(&chose), Knob::Exposure.get(&chose)), (Some(key), -0.4), "the paper chosen, its own exposure kept");
    // Twin: the open frame's settings carried whole would lay its exposure.
    assert_ne!(Knob::Exposure.get(&(paper.choose)(&negative, Some(key))), -0.4);
    let matrix = get("camera.matrix").and_then(|p| p.switch()).expect("the matrix switch");
    let turned = on(matrix.turned(true), &exposed);
    assert!((matrix.on)(&turned) && Knob::Exposure.get(&turned) == -0.4);
    assert!(!(matrix.on)(&on(matrix.turned(false), &turned)), "twin: turned off, it stands off");
}

#[test]
fn every_slider_writes_a_unit_its_quantity_allows() {
    let units = |p: &Param| p.slider().map(|k| (k.quantity(), [Some(k.readout.unit()), k.on_scan.map(|_| Unit::Pixels)]));
    for (id, (quantity, written)) in all().iter().filter_map(|p| Some((p.id, units(p)?))) {
        for unit in written.into_iter().flatten() {
            assert!(quantity.allows(unit), "{id} writes {unit:?}, which a {quantity:?} never counts");
        }
    }
    let temperature = get("colour.temperature").and_then(Param::slider).expect("Temperature is a slider");
    assert_eq!(temperature.quantity(), Quantity::Balance);
    // Twin: Temperature read in stops, as it once was, is refused.
    assert!(!temperature.quantity().allows(Readout::Stops.unit()));
    assert!(get("lighting.exposure").and_then(Param::slider).is_some_and(|k| k.quantity().allows(Unit::Stops)));
}

#[test]
fn a_figure_is_set_apart_in_its_language() {
    use oni_i18n::Language;
    let temperature = get("colour.temperature").and_then(Param::slider).expect("Temperature is a slider");
    let warm = temperature.figure(0.46, None, Language::French);
    assert_eq!((warm.lean, warm.value.as_str(), warm.unit, warm.spaced), (Some("Chaud"), "+0,46", "", false));
    let exposure = get("lighting.exposure").and_then(Param::slider).expect("Exposure is a slider");
    let dark = exposure.figure(-0.48, None, Language::French);
    assert_eq!((dark.lean, dark.value.as_str(), dark.unit, dark.spaced), (None, "\u{2212}0,48", "EV", true));
    assert_eq!(exposure.figure(-0.48, None, Language::English).value, "\u{2212}0.48");
    let saturation = get("colour.saturation").and_then(Param::slider).expect("Saturation is a slider");
    assert!(saturation.figure(0.12, None, Language::French).spaced && !saturation.figure(0.12, None, Language::English).spaced);
    // The desktop's one text keeps its English digits and its unit's old place.
    assert_eq!(exposure.readout(-0.48, None), "\u{2212}0.48 EV");
    assert_eq!(saturation.readout(0.12, None), "+12%");
    // Twin: a French figure joined is not the English text.
    assert_ne!(dark.joined(), exposure.readout(-0.48, None));
}

/// Photos that set each idle parameter aside: one with no flat-field, one on a contact sheet.
fn idling() -> Vec<PipelineSettings> {
    let bare = PipelineSettings::rest(ConversionMode::default(), true);
    let mut sheet = bare.clone();
    sheet.sheet = Some(oni_settings::frame::ContactSheetGrid {
        columns: 2,
        rows: 2,
        frames: 4,
        tile: oni_settings::cg::Size { width: 1.0, height: 1.0 },
        margin: 0.0,
        windows: None,
    });
    vec![bare, sheet]
}

/// The parameters idle on one of `photos` with no reason to give.
fn unexplained<'a>(params: impl IntoIterator<Item = &'a Param>, photos: &[PipelineSettings]) -> Vec<&'static str> {
    params.into_iter().filter(|p| photos.iter().any(|s| (p.idle)(s) && (p.why)(s).is_none())).map(|p| p.id).collect()
}

#[test]
fn every_idle_parameter_says_why() {
    let photos = idling();
    let idle: Vec<&str> = all().iter().filter(|p| photos.iter().any(|s| (p.idle)(s))).map(|p| p.id).collect();
    assert!(idle.contains(&"flat.amount") && idle.contains(&"sharpen.amount"), "{idle:?}");
    assert_eq!(unexplained(all(), &photos), Vec::<&str>::new());
    let flat = get("flat.amount").unwrap();
    assert_eq!((flat.why)(&photos[0]).and_then(|w| w.unlocks), Some(Unlock::FlatField));
    // Twin: the same parameter idle with its reason dropped is caught.
    let mute = Param { why: |_| None, ..registry::all().into_iter().find(|p| p.id == "flat.amount").unwrap() };
    assert_eq!(unexplained([&mute], &photos), vec!["flat.amount"]);
}

#[test]
fn a_control_rests_alone() {
    let s = PipelineSettings::rest(ConversionMode::default(), true);
    let exposure = get("lighting.exposure").unwrap();
    let k = exposure.slider().unwrap();
    let moved = get("colour.temperature").unwrap().slider().unwrap().knob.set(&k.knob.set(&s, 0.7), 0.3);
    let rested = exposure.rested(&moved).expect("a moved slider comes back");
    assert_eq!(k.knob.get(&rested), k.rest.of(k.knob, &moved, Modes::current()));
    // Every other knob unchanged: the temperature moved stays moved.
    let temperature = get("colour.temperature").unwrap().slider().unwrap();
    assert_eq!(temperature.knob.get(&rested), temperature.knob.get(&moved));
    assert_eq!(k.knob.set(&rested, k.knob.get(&moved)), moved, "only exposure differs");
    // Twin: a slider already at rest gives none.
    assert_eq!(exposure.rested(&rested), None);
    assert!(get("crop.angle").is_some_and(|p| p.rested(&s).is_none()), "a control at rest");
}
