use super::*;

fn moved(id: &str, s: &PipelineSettings, v: f32) -> PipelineSettings {
    let k = oni_params::get(id).and_then(Param::slider).expect("a slider");
    k.knob.set(s, v)
}

#[test]
fn an_undo_names_each_control_it_moved_in_the_panels_order() {
    let s = PipelineSettings::default();
    let warmer = moved("colour.temperature", &moved("lighting.exposure", &s, 0.35), 0.2);
    let ids = |c: Vec<Change>| c.into_iter().map(|c| c.id).collect::<Vec<_>>();
    // Temperature takes the balance's name with it: the square that holds both is told once, before Lighting.
    let taken = ids(changes(Some(&warmer), Some(&s), None));
    assert_eq!(taken, [Some(FIELD.to_string()), Some("lighting.exposure".to_string())]);
    // Twin: the same settings on both sides moved nothing a control shows.
    assert_eq!(changes(Some(&s), Some(&s), None), vec![Change { id: None, label: tr("Edits").to_string() }]);
}

#[test]
fn each_channels_gain_is_the_photos_own_effect_and_the_flat_field_the_rolls() {
    let of = |id| roll_wide(oni_params::get(id).expect("a parameter"));
    assert!(["filtration.red", "filtration.green", "filtration.blue", "stretch.red", "stretch.green", "stretch.blue"].into_iter().all(|id| !of(id)));
    // Twin: the rest of the Roll tab and the stock stay the roll's.
    assert!(of("flat.amount") && of("highlights.ceiling") && of("film.stock"));
}

/// Every slider the panel lays on a negative's and a digital photo's settings.
fn sliders() -> Vec<(&'static oni_params::control::Slider, PipelineSettings)> {
    let negative = PipelineSettings { mode: oni_settings::ConversionMode::Negative, ..PipelineSettings::default() };
    [PipelineSettings::default(), negative]
        .into_iter()
        .flat_map(|s| oni_params::all().iter().filter(|p| reached(p, &s)).filter_map(Param::slider).map(|k| (k, s.clone())).collect::<Vec<_>>())
        .collect()
}

#[test]
fn a_readout_s_box_holds_its_value_anywhere_on_its_track() {
    let (all, chars) = (sliders(), |v: &str| v.chars().count());
    assert!(all.len() > 20, "{} sliders", all.len());
    for language in [oni_i18n::Language::English, oni_i18n::Language::French] {
        for (k, s) in &all {
            let rest = k.rest.of(k.knob, s, oni_core::auto::Modes::current());
            for i in 0..64 {
                let stored = k.at(s, i as f32 / 63.0);
                let read = Readout::of(k, s, stored, rest, language);
                assert!(chars(&read.value) <= chars(&read.widest), "{:?} {language:?}: {} past {}", k.knob, read.value, read.widest);
            }
        }
    }
    // Twin: the rest's digits alone are narrower than a signed end's on Exposure.
    let exposure = param("lighting.exposure").unwrap().slider().unwrap();
    let s = PipelineSettings::default();
    let rest = exposure.rest.of(exposure.knob, &s, oni_core::auto::Modes::current());
    let low = Readout::of(exposure, &s, exposure.travel(&s).0, rest, oni_i18n::Language::English);
    assert!(chars(&exposure.figure(rest, None, oni_i18n::Language::English).value) < chars(&low.value));
}

#[test]
fn a_readout_reads_at_rest_on_its_rest_alone() {
    let english = oni_i18n::Language::English;
    for (k, s) in sliders() {
        let rest = k.rest.of(k.knob, &s, oni_core::auto::Modes::current());
        assert!(Readout::of(k, &s, rest, rest, english).at_rest, "{:?}", k.knob);
        let up = k.shown_steps(&s, rest, 1);
        let off = if up == rest { k.shown_steps(&s, rest, -1) } else { up };
        assert!(!Readout::of(k, &s, off, rest, english).at_rest, "{:?} one notch off at {off}", k.knob);
    }
    // Twin: a thousandth of a stop moves Exposure's value, not what it reads.
    let exposure = param("lighting.exposure").unwrap().slider().unwrap();
    let s = PipelineSettings::default();
    let rest = exposure.rest.of(exposure.knob, &s, oni_core::auto::Modes::current());
    assert!(Readout::of(exposure, &s, rest + 0.001, rest, english).at_rest);
}

#[test]
fn a_block_s_capitals_keep_its_accents() {
    let lighting = oni_i18n::translated(oni_i18n::Language::French, "Lighting", None).expect("French");
    assert_eq!(lighting, "Lumière");
    assert_eq!(caps(lighting), "LUMIÈRE");
    // Twin: capitals cased as ASCII lose the accent's capital.
    assert_ne!(lighting.to_ascii_uppercase(), "LUMIÈRE");
}

/// Each control of the panel by its id, whether it is departed, its keys' too.
fn departures(core: &Core) -> Vec<(String, bool)> {
    let mut all = Vec::new();
    for c in core.panel().expect("a panel").into_iter().flat_map(|b| b.controls) {
        match c {
            Control::Slider { id, departed, keys, .. } => {
                all.push((id, departed));
                all.extend(keys.into_iter().map(|k| (k.id, k.departed)));
            }
            Control::Choice { id, departed, .. } => all.push((id, departed)),
            Control::Keys { id, departed, keys, .. } | Control::Field { id, departed, keys, .. } => {
                all.push((id, departed));
                all.extend(keys.into_iter().map(|k| (k.id, k.departed)));
            }
        }
    }
    all
}

fn departed(core: &Core, id: &str) -> bool {
    departures(core).into_iter().any(|(i, d)| i == id && d)
}

#[test]
fn every_control_departs_by_its_own_command_and_comes_back_with_the_undo() {
    let Some((root, core)) = crate::roll::tests::prepared("departed") else {
        return crate::skipped("SKIPPED departed: no device or nothing read");
    };
    core.open_photo(0).expect("a prepared photo");
    core.reset();
    let fresh = departures(&core);
    assert!(fresh.len() > 10 && fresh.iter().all(|(_, d)| !d), "{fresh:?}");
    // A slider set, then laid back on its rest by a double tap.
    core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
    core.end_gesture();
    assert!(departed(&core, "lighting.exposure"));
    core.undo();
    assert!(!departed(&core, "lighting.exposure"), "the undo lays it back");
    core.set_slider("lighting.exposure".into(), 0.3).expect("a slider");
    core.rest_slider("lighting.exposure".into()).expect("a rest");
    assert!(!departed(&core, "lighting.exposure"), "a double tap lays it on its rest");
    // A choice on another option.
    let panel = core.panel().expect("a panel");
    let controls: Vec<&Control> = panel.iter().flat_map(|b| &b.controls).collect();
    let choice = controls.iter().find_map(|c| match c {
        Control::Choice { id, options, chosen, idle: false, .. } => options.iter().find(|o| o.key != *chosen).map(|o| (id.clone(), o.key.clone())),
        _ => None,
    });
    let (id, key) = choice.expect("a choice of two options");
    core.choose(id.clone(), key).expect("a choice");
    assert!(departed(&core, &id), "{id}");
    core.undo();
    assert!(!departed(&core, &id), "{id} after the undo");
    // A key the fresh frame leaves unpressed, pressed.
    let key = controls.iter().find_map(|c| match c {
        Control::Keys { keys, .. } | Control::Slider { keys, .. } | Control::Field { keys, .. } => {
            keys.iter().find(|k| !k.pressed).map(|k| k.id.clone())
        }
        _ => None,
    });
    let id = key.expect("a key the fresh frame leaves unpressed");
    core.press(id.clone()).expect("a press");
    assert!(departed(&core, &id), "{id}");
    core.undo();
    assert!(!departed(&core, &id), "{id} after the undo");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_fine_readout_reads_one_more_place_in_the_app_s_language() {
    let exposure = param("lighting.exposure").unwrap().slider().unwrap();
    let s = PipelineSettings::default();
    let french = oni_i18n::Language::French;
    assert_eq!(Readout::fine(exposure, &s, -0.482, 0.0, french).value, "−0,482");
    // Twin: the plain readout stops a place short.
    assert_eq!(Readout::of(exposure, &s, -0.482, 0.0, french).value, "−0,48");
}

#[test]
fn a_choice_is_retouched_once_a_value_it_lays_moves() {
    let p = param("tone.paper").unwrap();
    let oni_params::Control::Choice(c) = &p.control else { panic!("a choice") };
    let base = PipelineSettings { mode: oni_settings::ConversionMode::Negative, ..PipelineSettings::default() };
    let key = (c.options)(&base, prefs()).into_iter().rev().find_map(|e| e.key).expect("a paper");
    let papered = (c.choose)(&base, Some(key));
    let retouched = |s: &PipelineSettings| match control(p, s) {
        Some(Control::Choice { retouched, chosen, .. }) => (retouched, chosen),
        _ => panic!("a choice"),
    };
    assert_eq!(retouched(&papered), (false, Some(key.to_string())));
    let compression = param("tone.compression").unwrap().slider().unwrap();
    let now = compression.position(&papered, compression.knob.get(&papered));
    let moved = moved("tone.compression", &papered, if now > 0.5 { 0.1 } else { 0.9 });
    // Twin: the paper still chosen, its compression moved by hand.
    assert_eq!(retouched(&moved), (true, Some(key.to_string())));
    // Every option of every choice, freshly taken, is no retouch.
    for p in oni_params::all() {
        let oni_params::Control::Choice(c) = &p.control else { continue };
        for s in [PipelineSettings::default(), base.clone()] {
            for e in (c.options)(&s, prefs()) {
                let taken = (c.choose)(&s, e.key);
                if let Some(Control::Choice { retouched, .. }) = control(p, &taken) {
                    assert!(!retouched, "{} {:?}", p.id, e.key);
                }
            }
        }
    }
}

#[test]
fn a_control_rests_by_its_id_one_step() {
    let Some((root, core)) = crate::roll::tests::prepared("rest-control") else {
        return crate::skipped("SKIPPED the rest: no device or nothing read");
    };
    core.open_photo(0).expect("a prepared photo");
    core.begin_gesture();
    core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
    core.end_gesture();
    assert!(departed(&core, "lighting.exposure"));
    // Past the history's join window, as a hand's double tap comes after its drag.
    std::thread::sleep(std::time::Duration::from_millis(500));
    core.rest_control("lighting.exposure".into()).expect("a rest");
    assert!(!departed(&core, "lighting.exposure"), "on its rest");
    assert!(!core.lock().store.holding());
    core.undo();
    assert!(departed(&core, "lighting.exposure"), "one step undoes it");
    // Twin: keys have no rest of their own.
    let keys = core.panel().unwrap().into_iter().flat_map(|b| b.controls).find_map(|c| match c {
        Control::Keys { id, .. } => Some(id),
        _ => None,
    });
    if let Some(id) = keys {
        assert!(core.rest_control(id).is_err());
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_photo_rests_where_the_reset_lays_it() {
    let Some((root, core)) = crate::roll::tests::prepared("rested") else {
        return crate::skipped("SKIPPED rested: no device or nothing read");
    };
    assert!(!core.rested(), "no photo open");
    core.open_photo(0).expect("a prepared photo");
    core.reset();
    assert!(core.rested());
    core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
    core.end_gesture();
    // Twin: one slider moved is something a reset would change.
    assert!(!core.rested());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_scanned_negative_lays_the_flat_field_block() {
    let negative = PipelineSettings { mode: oni_settings::ConversionMode::Negative, ..PipelineSettings::default() };
    let laid = |s: &PipelineSettings| oni_params::all().iter().filter(|p| reached(p, s)).any(|p| p.block == "Flat-Field");
    assert!(laid(&negative), "its amount reached, idle until a mask is laid");
    // Twin: the curves stay on the desktop whatever the photo.
    assert!(!oni_params::all().iter().filter(|p| reached(p, &negative)).any(|p| p.block == "Curves"));
}

#[test]
fn the_phone_names_the_flat_field_its_own_way_and_the_desktop_keeps_its_word() {
    let french = Language::French;
    assert_eq!(worded(french, "Flat-Field"), "Photo de la lumière seule");
    assert_eq!(worded(french, "Available with a flat-field"), "Disponible avec une photo de la lumière seule");
    assert_eq!(oni_i18n::translated(french, "Flat-Field", None), Some("Flat-field"), "the desktop keeps its word");
    assert_eq!(oni_i18n::translated(french, "Available with a flat-field", None), Some("Disponible avec un flat-field"));
    assert_eq!(worded(Language::Spanish, "Flat-Field"), "Foto de la luz sola");
    assert_eq!(worded(Language::English, "Flat-Field"), "Flat-Field");
    // Twin: a text the phone words as the desktop does falls through to the shared catalogue, not to English.
    assert_eq!(worded(french, "Lighting"), "Lumière");
    assert_ne!(worded(french, "Flat-Field"), oni_i18n::translated(french, "Flat-Field", None).unwrap());
}

#[test]
fn an_idle_control_says_why_and_the_step_that_brings_it_in() {
    let reason = |s: &PipelineSettings| match control(param("flat.amount").unwrap(), s) {
        Some(Control::Slider { idle, idle_reason, .. }) => (idle, idle_reason),
        _ => panic!("a slider"),
    };
    let unmasked = PipelineSettings::default();
    let (idle, why) = reason(&unmasked);
    assert!(idle);
    assert_eq!(why.map(|w| (w.said, w.prepare)), Some((worded(oni_i18n::current(), "Available with a flat-field").to_string(), Some(PrepareStep::FlatField))));
    // Twin: a masked photo's flat-field acts, and says nothing.
    let mut masked = unmasked.clone();
    masked.flat_field.mask = oni_settings::frame::FlatFieldMask::ValoiEasy35V1;
    assert_eq!(reason(&masked), (false, None));
}

#[test]
fn the_vignette_s_reach_and_shape_wait_for_one_laid() {
    let mut s = PipelineSettings::default();
    let waits = |s: &PipelineSettings| {
        ["effects.vignette-reach", "effects.vignette-shape"].map(|id| match control(param(id).unwrap(), s) {
            Some(Control::Slider { idle, idle_reason, .. } | Control::Choice { idle, idle_reason, .. }) => (idle, idle_reason.map(|w| w.said)),
            _ => panic!("a slider or a choice"),
        })
    };
    let why = worded(oni_i18n::current(), "Available with a vignette").to_string();
    assert_eq!(waits(&s), [(true, Some(why.clone())), (true, Some(why))]);
    // Twin: a vignette laid takes both.
    s.vignette.stops = -1.0;
    assert_eq!(waits(&s), [(false, None), (false, None)]);
    let oni_params::Control::Choice(shape) = &param("effects.vignette-shape").unwrap().control else { panic!("a choice") };
    let round = (shape.choose)(&s, Some("circle"));
    assert!(round.vignette.circular && round.vignette.stops == -1.0 && (shape.chosen)(&round) == Some("circle"));
    assert_eq!((shape.choose)(&round, Some("oval")), s);
}

/// What the phone keeps out of its row, a colour photo's points, its gains and stretches among them, stands in it only
/// while a photo carries it off its rest, so nothing acts unseen.
#[test]
fn a_slider_kept_out_of_the_row_comes_back_while_a_photo_carries_it() {
    use oni_settings::ConversionMode::{Digital, Monochrome, Negative};
    for mode in [Negative, Monochrome, Digital] {
        let s = PipelineSettings::rest(mode, true);
        let in_row = |s: &PipelineSettings, id: &str| oni_params::all().iter().any(|p| p.id == id && reached(p, s));
        for p in oni_params::all().iter().filter(|p| aside(p, &s) && (p.shown)(&s, prefs())) {
            let k = p.slider().expect("sliders alone are kept aside");
            assert!(!in_row(&s, p.id), "{mode:?} {}", p.id);
            // Twin: moved, and live, it stands there; its reach alone waits for a vignette.
            let mut moved = k.knob.set(&s, k.range.0 * 0.3 + k.range.1 * 0.7);
            moved.vignette.stops = -1.0;
            assert!(in_row(&moved, p.id), "{mode:?} {}", p.id);
        }
        assert_eq!(["lighting.white", "lighting.black"].map(|id| in_row(&s, id)), [mode == Monochrome; 2]);
        assert!(["lighting.highlights", "lighting.shadows", "lighting.hyper-tone", "lighting.shoulder"].iter().all(|id| in_row(&s, id)), "{mode:?}");
    }
}

/// The vignette's shape is a key beside its slider, its second option's, told under that slider once undone.
#[test]
fn the_vignette_s_shape_is_a_key_beside_its_slider() {
    let s = PipelineSettings::default();
    let key = |s: &PipelineSettings| match control(param("effects.vignette").unwrap(), s) {
        Some(Control::Slider { keys, .. }) => keys.into_iter().map(|k| (k.id, k.label, k.pressed)).collect::<Vec<_>>(),
        _ => panic!("a slider"),
    };
    let circle = |pressed| vec![("effects.vignette-shape".to_string(), tr("Circle").to_string(), pressed)];
    assert_eq!(key(&s), circle(false));
    let mut round = s.clone();
    round.vignette.circular = true;
    assert_eq!(key(&round), circle(true));
    assert_eq!(changes(Some(&round), Some(&s), None)[0].id.as_deref(), Some("effects.vignette"));
    assert!(turned_over("effects.vignette-shape", &s).is_some());
    // Twin: no other choice is pressed as a key.
    assert!(turned_over("tone.paper", &s).is_none());
}

#[test]
fn an_undo_that_moved_no_control_says_its_step() {
    let s = PipelineSettings::default();
    let mut turned = s.clone();
    turned.geometry.quarter_turns = 1;
    assert_eq!(changes(Some(&turned), Some(&s), None), vec![Change { id: None, label: tr("Rotate").to_string() }]);
    let mut mirrored = s.clone();
    mirrored.geometry.mirrored = true;
    assert_eq!(changes(Some(&s), Some(&mirrored), None)[0].label, tr("Mirror Horizontally"));
    let named = changes(Some(&turned), Some(&s), Some("Prepare".to_string()));
    assert_eq!(named[0].label, "Prepare", "a step's own name first");
    let mut cropped = turned.clone();
    cropped.geometry.crop = oni_settings::cg::Rect { x: 0.1, y: 0.1, width: 0.5, height: 0.5 };
    assert_eq!(changes(Some(&s), Some(&cropped), None)[0].label, tr("Crop"), "a turn that came with a crop is the crop's");
    // Twin: a turn read as a mirror would name the other key.
    assert_ne!(changes(Some(&turned), Some(&s), None)[0].label, tr("Mirror Horizontally"));
}

#[test]
fn the_square_is_one_step_a_gesture_and_its_keys_lie_where_a_press_lays_them() {
    let Some((root, core)) = crate::roll::tests::prepared("square") else {
        return crate::skipped("SKIPPED square: no device or nothing read");
    };
    core.open_photo(0).expect("a prepared photo");
    core.reset();
    let at = |core: &Core| {
        let controls = core.panel().expect("a panel").into_iter().flat_map(|b| b.controls);
        controls
            .into_iter()
            .find_map(|c| if let Control::Field { across, up, .. } = c { Some((across.at, up.at)) } else { None })
            .expect("a square")
    };
    let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
    assert!(near(at(&core), (0.5, 0.5)));
    core.begin_gesture();
    core.set_field(0.6, 0.45).expect("a square");
    core.set_field(0.7, 0.4).expect("a square");
    core.end_gesture();
    assert!(near(at(&core), (0.7, 0.4)) && departed(&core, FIELD));
    let undone = core.undo();
    assert_eq!(undone.first().and_then(|c| c.id.clone()), Some(FIELD.to_string()));
    assert!(near(at(&core), (0.5, 0.5)) && !departed(&core, FIELD), "one undo takes the whole gesture back");
    // Every key read lies where its press then lays the point, and asking lays nothing.
    let places = core.field_places().expect("the places");
    assert!(near(at(&core), (0.5, 0.5)) && places.iter().any(|p| p.key == "balance.original"));
    for p in &places {
        core.press(p.key.clone()).expect("a press");
        assert!(near(at(&core), (p.across, p.up)), "{p:?}");
        assert!(p.from.as_ref().is_none_or(|from| places.iter().any(|q| q.key == *from)), "{p:?}");
    }
    assert_eq!(places.iter().filter(|p| p.from.is_none()).count(), 1, "the one at rest alone departs from none");
    core.rest_control(FIELD.into()).expect("a rest");
    assert!(near(at(&core), (0.5, 0.5)) && !departed(&core, FIELD));
    // A drag let go on a key's place ends on that key, in the drag's own step.
    let last = places.last().expect("a place");
    core.begin_gesture();
    core.set_field(0.7, 0.4).expect("a square");
    core.press(last.key.clone()).expect("a press");
    core.end_gesture();
    assert!(near(at(&core), (last.across, last.up)));
    core.undo();
    assert!(near(at(&core), (0.5, 0.5)), "one undo takes the drag and its key back");
    let _ = std::fs::remove_dir_all(&root);
}
