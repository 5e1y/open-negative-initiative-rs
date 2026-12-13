//! One selection: frames open together are edited alike, each reading the step off its own settings, so no frame
//! takes another's value of a field the step did not set, and what a roll shares goes on from each frame to its roll.

use super::*;
use crate::command::Each;
use oni_settings::frame::RollReference;
use oni_settings::{PaperStock, VirtualStock};

/// RAWs named `names` in a fresh folder, each sidecar `of` its name, the store open on the first.
fn frames(label: &str, names: &[&str], of: impl Fn(&str) -> PipelineSettings) -> (EditorStore, std::path::PathBuf, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("oni-core-store-one-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<String> = names.iter().map(|n| dir.join(n).to_string_lossy().into_owned()).collect();
    for (p, n) in paths.iter().zip(names) {
        std::fs::write(p, b"").unwrap();
        sidecar::write(&of(n), Path::new(p), WriteOptions::default()).unwrap();
    }
    let mut store = EditorStore::new(Archive::new(paths.clone(), |_: &Path| true));
    store.open(&paths[0]).unwrap();
    (store, dir, paths)
}

fn read(p: &str) -> PipelineSettings {
    sidecar::read(Path::new(p), true).unwrap().settings
}

fn shooting(s: &PipelineSettings) -> Option<f32> {
    s.film().map(|f| f.exposure)
}

/// A digital photo shot on film `film` at `shot`, exposed `exposure` and printed on paper `paper`.
fn digital(film: usize, shot: f32, exposure: f32, paper: usize) -> PipelineSettings {
    let mut s = PipelineSettings::rest(ConversionMode::Digital, true).picking(VirtualStock::all()[film]);
    s.virtual_film = s.virtual_film.map(|f| oni_settings::VirtualFilm { exposure: shot, ..f });
    (s.print.exposure, s.print_paper) = (exposure, Some(PaperStock::all()[paper]));
    s
}

#[test]
fn a_choice_on_frames_together_lays_each_its_own_and_copies_no_value_it_did_not_set() {
    let (mut store, dir, paths) = frames("choice", &["a.NEF", "b.NEF"], |n| if n == "a.NEF" { digital(0, 0.0, 0.5, 0) } else { digital(1, 1.0, -0.3, 1) });
    let b = &paths[1];
    store.set_together(vec![b.clone()]);
    let paper = PaperStock::all()[2];
    let before = read(b);
    store.apply_at(Command::Each(Each::new(move |_, s| s.on_paper(Some(paper)))), 0.0);
    assert_eq!(read(b), before.on_paper(Some(paper)), "b takes the paper on its own settings, and nothing else moves");
    assert_eq!((read(b).print.exposure, shooting(&read(b))), (-0.3, Some(1.0)), "its exposures stay its own");
    let film = VirtualStock::all()[2];
    let before = read(b);
    store.apply_at(Command::Each(Each::new(move |_, s| s.picking(film))), 5.0);
    assert_eq!(read(b), before.picking(film), "a film chosen on its own settings");
    assert_eq!(shooting(&read(b)), Some(1.0), "its shooting exposure kept");
    // Twin: the open frame's settings written whole land its shooting exposure on b, a value no choice set there.
    let next = store.settings().picking(VirtualStock::all()[0]);
    store.apply_at(Command::Write(Box::new(next)), 10.0);
    assert_eq!(shooting(&read(b)), shooting(store.settings()), "the open frame's own value copied");
    assert_ne!(shooting(&read(b)), Some(1.0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rest_on_frames_together_lays_each_frame_on_its_own_rest() {
    // Halation rests on a digital photo's film and on none on a scanned negative.
    let knob = Knob::HalationAmount;
    let rest = move |s: &PipelineSettings| knob.get(&PipelineSettings::rest(s.mode, s.decoded_from_mosaic));
    let off = move |mode| {
        let s = PipelineSettings::rest(mode, true);
        knob.set(&s, rest(&s) + 0.2)
    };
    let (mut store, dir, paths) = frames("rest", &["a.NEF", "b.NEF"], |n| off(if n == "a.NEF" { ConversionMode::Digital } else { ConversionMode::Negative }));
    let b = &paths[1];
    store.set_together(vec![b.clone()]);
    assert!((rest(store.settings()) - rest(&read(b))).abs() > 0.1, "a digital photo and a negative rest apart");
    store.apply_at(Command::Each(Each::new(move |_, s| knob.set(s, rest(s)))), 0.0);
    assert!((knob.get(store.settings()) - rest(store.settings())).abs() < 1e-6, "the open frame on its own rest");
    assert!((knob.get(&read(b)) - rest(&read(b))).abs() < 1e-6, "b on its own: {}", knob.get(&read(b)));
    // Twin: the open frame's rest set as one value lands b off its own.
    store.apply_at(Command::Set { knob, value: rest(store.settings()) }, 5.0);
    assert!((knob.get(&read(b)) - rest(&read(b))).abs() > 0.1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_gain_and_a_film_type_on_frames_together_reach_each_frame_s_roll_from_that_frame() {
    let rolls: Vec<Id> = (0..3).map(|_| Id::new()).collect();
    let on = |roll: usize, red: f32| {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.roll_reference = Some(RollReference { id: rolls[roll], stops: [0.0; 3], black: [0.0; 3], white: [3.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false });
        s.gains.stops[0] = red;
        s
    };
    // a on the first roll; b, then d beside it, on the second; e alone on the third.
    let (mut store, dir, paths) = frames("rolls", &["a.NEF", "b.NEF", "d.NEF", "e.NEF"], |n| match n {
        "a.NEF" => on(0, 0.0),
        "e.NEF" => on(2, 0.1),
        _ => on(1, 0.1),
    });
    let [b, d, e] = [&paths[1], &paths[2], &paths[3]];
    store.set_together(vec![b.clone()]);
    store.apply_at(Command::Step { knob: Knob::Gain(crate::knob::Channel::Red), by: 0.2 }, 0.0);
    assert!((read(b).gains.stops[0] - 0.3).abs() < 1e-5, "b moves from its own gain: {}", read(b).gains.stops[0]);
    assert_eq!(read(d).gains, read(b).gains, "its roll takes the gains b holds");
    assert_eq!(read(e).gains.stops[0], 0.1, "twin: a roll no frame together stands on keeps its own");
    store.apply_at(Command::Mode(ConversionMode::Monochrome), 5.0);
    assert_eq!([read(b).mode, read(d).mode, read(e).mode], [ConversionMode::Monochrome, ConversionMode::Monochrome, ConversionMode::Negative]);
    // Twin: the open frame's own gains written whole stay on its roll, never on b's.
    let mut next = store.settings().clone();
    next.gains.stops[0] = 0.9;
    store.apply_at(Command::Write(Box::new(next)), 10.0);
    assert!((read(b).gains.stops[0] - 0.3).abs() < 1e-5, "b keeps its roll's gains: {}", read(b).gains.stops[0]);
    let _ = std::fs::remove_dir_all(&dir);
}
