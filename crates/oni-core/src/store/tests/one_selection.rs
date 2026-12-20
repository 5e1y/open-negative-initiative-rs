//! One selection: frames open together are edited alike, each reading the step off its own settings, so no frame
//! takes another's value of a field the step did not set, and what a roll shares goes on from each frame to its roll;
//! one step for all, undone on all, a frame whose sidecar takes no write left as it is.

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

/// `p` as its sidecar holds it once the frames open are written.
fn written(store: &mut EditorStore, p: &str) -> PipelineSettings {
    store.flush();
    read(p)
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
    assert!(joined(&mut store, std::slice::from_ref(b)));
    let paper = PaperStock::all()[2];
    let before = read(b);
    store.apply_at(Command::Each(Each::new(move |_, s| s.on_paper(Some(paper)))), 0.0);
    assert_eq!(written(&mut store, b), before.on_paper(Some(paper)), "b takes the paper on its own settings, and nothing else moves");
    assert_eq!((read(b).print.exposure, shooting(&read(b))), (-0.3, Some(1.0)), "its exposures stay its own");
    let film = VirtualStock::all()[2];
    let before = read(b);
    store.apply_at(Command::Each(Each::new(move |_, s| s.picking(film))), 5.0);
    assert_eq!(written(&mut store, b), before.picking(film), "a film chosen on its own settings");
    assert_eq!(shooting(&read(b)), Some(1.0), "its shooting exposure kept");
    // Twin: the first frame's settings written whole land its shooting exposure on b, a value no choice set there.
    let next = store.settings().picking(VirtualStock::all()[0]);
    store.apply_at(Command::Write(Box::new(next)), 10.0);
    assert_eq!(shooting(&written(&mut store, b)), shooting(store.settings()), "the first frame's own value copied");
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
    assert!(joined(&mut store, std::slice::from_ref(b)));
    assert!((rest(store.settings()) - rest(&read(b))).abs() > 0.1, "a digital photo and a negative rest apart");
    store.apply_at(Command::Each(Each::new(move |_, s| knob.set(s, rest(s)))), 0.0);
    assert!((knob.get(store.settings()) - rest(store.settings())).abs() < 1e-6, "the first frame on its own rest");
    let on_b = written(&mut store, b);
    assert!((knob.get(&on_b) - rest(&on_b)).abs() < 1e-6, "b on its own: {}", knob.get(&on_b));
    // Twin: the first frame's rest set as one value lands b off its own.
    store.apply_at(Command::Set { knob, value: rest(store.settings()) }, 5.0);
    let on_b = written(&mut store, b);
    assert!((knob.get(&on_b) - rest(&on_b)).abs() > 0.1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_gain_and_a_film_type_on_frames_together_reach_each_frame_s_roll_from_that_frame() {
    let rolls: Vec<Id> = (0..3).map(|_| Id::new()).collect();
    let on = |roll: usize, red: f32| {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.roll_reference = Some(RollReference { id: rolls[roll], stops: [0.0; 3], black: [0.0; 3], white: [3.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: None });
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
    assert!(joined(&mut store, std::slice::from_ref(b)));
    store.apply_at(Command::Step { knob: Knob::Gain(crate::knob::Channel::Red), by: 0.2 }, 0.0);
    assert!((written(&mut store, b).gains.stops[0] - 0.3).abs() < 1e-5, "b moves from its own gain: {}", read(b).gains.stops[0]);
    assert_eq!(read(d).gains, read(b).gains, "its roll takes the gains b holds");
    assert_eq!(read(e).gains.stops[0], 0.1, "twin: a roll no frame together stands on keeps its own");
    store.apply_at(Command::Mode(ConversionMode::Monochrome), 5.0);
    store.flush();
    assert_eq!([read(b).mode, read(d).mode, read(e).mode], [ConversionMode::Monochrome, ConversionMode::Monochrome, ConversionMode::Negative]);
    // Twin: the first frame's own gains written whole stay on its roll, never on b's.
    let mut next = store.settings().clone();
    next.gains.stops[0] = 0.9;
    store.apply_at(Command::Write(Box::new(next)), 10.0);
    assert!((written(&mut store, b).gains.stops[0] - 0.3).abs() < 1e-5, "b keeps its roll's gains: {}", read(b).gains.stops[0]);
    let _ = std::fs::remove_dir_all(&dir);
}

fn vignetted(stops: f32) -> PipelineSettings {
    PipelineSettings { vignette: oni_settings::blocks::Vignette { stops }, ..PipelineSettings::rest(ConversionMode::Negative, true) }
}

#[test]
fn one_undo_takes_a_step_back_on_every_frame_open() {
    let (mut store, dir, paths) = frames("undo-three", &["a.NEF", "b.NEF", "c.NEF"], |n| vignetted(if n == "b.NEF" { -0.7 } else { -0.4 }));
    let own: Vec<PipelineSettings> = paths.iter().map(|p| read(p)).collect();
    assert!(joined(&mut store, &paths[1..]));
    store.hold();
    store.apply_at(Command::Step { knob: Knob::Vignette, by: 0.2 }, 0.0);
    store.apply_at(Command::Step { knob: Knob::Vignette, by: 0.1 }, 0.1);
    store.release_at(0.2);
    store.flush();
    // Twin: every frame moved, so an undo laying two of the three back would leave the third off its own.
    assert!(paths.iter().zip(&own).all(|(p, own)| read(p) != *own), "each frame took the step");
    assert_eq!(store.history().undo_paths().len(), 3, "one step over the three");
    store.undo();
    store.flush();
    assert!(paths.iter().zip(&own).all(|(p, own)| read(p) == *own), "one undo lays each back on its own");
    assert!(!store.can_undo(), "one step");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_roll_field_moved_over_two_rolls_reaches_each_roll_from_its_own_frame() {
    let rolls = [Id::new(), Id::new()];
    let on = |roll: usize, red: f32| {
        let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
        s.roll_reference = Some(RollReference { id: rolls[roll], stops: [0.0; 3], black: [0.0; 3], white: [3.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: None });
        s.gains.stops[0] = red;
        s
    };
    // a and b on the first roll, c and d on the second; a and c open.
    let (mut store, dir, paths) = frames("two-rolls", &["a.NEF", "b.NEF", "c.NEF", "d.NEF"], |n| match n {
        "a.NEF" | "b.NEF" => on(0, 0.0),
        _ => on(1, 0.5),
    });
    let [b, c, d] = [&paths[1], &paths[2], &paths[3]];
    assert!(joined(&mut store, std::slice::from_ref(c)));
    store.apply_at(Command::Step { knob: Knob::Gain(crate::knob::Channel::Red), by: 0.1 }, 0.0);
    store.flush();
    let red = |p: &str| read(p).gains.stops[0];
    assert!((red(b) - 0.1).abs() < 1e-5, "the first roll's frame not open takes a's gain: {}", red(b));
    assert!((red(d) - 0.6).abs() < 1e-5, "the second roll's takes c's own: {}", red(d));
    // Twin: the second roll laid from the first frame's value would stand d on 0.1.
    assert!((red(d) - store.settings().gains.stops[0]).abs() > 0.1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `p`'s sidecar made a newer version's, which this one reads and never writes; its bytes.
fn made_newer(p: &str) -> Vec<u8> {
    let url = sidecar::url_for(Path::new(p));
    let mut newer: serde_json::Value = serde_json::from_slice(&std::fs::read(&url).unwrap()).unwrap();
    newer["version"] = (document::VERSION + 1).into();
    std::fs::write(&url, serde_json::to_vec(&newer).unwrap()).unwrap();
    std::fs::read(&url).unwrap()
}

#[test]
fn a_frame_open_whose_sidecar_takes_no_write_takes_no_step_and_says_so() {
    let (mut store, dir, paths) = frames("read-only", &["a.NEF", "b.NEF", "c.NEF"], |_| vignetted(-0.4));
    let url = sidecar::url_for(Path::new(&paths[1]));
    let before = made_newer(&paths[1]);
    assert!(joined(&mut store, &paths[1..]));
    store.failure = None;
    store.apply_at(Command::Step { knob: Knob::Vignette, by: 0.3 }, 0.0);
    store.flush();
    assert_eq!(std::fs::read(&url).unwrap(), before, "the newer sidecar stands");
    assert_eq!(store.live(&paths[1]).map(|s| s.vignette.stops), Some(-0.4), "and shows no step");
    assert!(store.failure.as_deref().is_some_and(|f| f.contains('1')), "said: {:?}", store.failure);
    // Twin: the frames beside it that take writes take the step.
    assert!((read(&paths[2]).vignette.stops + 0.1).abs() < 1e-5, "{}", read(&paths[2]).vignette.stops);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_undo_reaching_a_frame_open_that_takes_no_write_leaves_it_and_says_so() {
    let (mut store, dir, paths) = frames("undo-read-only", &["a.NEF", "b.NEF", "c.NEF"], |_| vignetted(-0.4));
    assert!(joined(&mut store, &paths[1..]));
    store.apply_at(Command::Step { knob: Knob::Vignette, by: 0.2 }, 0.0);
    store.close();
    let before = made_newer(&paths[1]);
    assert_eq!(store.open_frames(&paths, |_, _| {}), Joined::Joined);
    store.failure = None;
    store.undo();
    store.flush();
    assert_eq!(store.live(&paths[1]).map(|s| s.vignette.stops), Some(-0.2), "b shows what its sidecar holds");
    assert_eq!(std::fs::read(sidecar::url_for(Path::new(&paths[1]))).unwrap(), before, "and its newer sidecar stands");
    assert!(store.failure.as_deref().is_some_and(|f| f.contains('1')), "said: {:?}", store.failure);
    // Twin: the frames beside it that take writes go back.
    assert!([&paths[0], &paths[2]].iter().all(|p| (read(p).vignette.stops + 0.4).abs() < 1e-5));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_panel_and_a_written_edit_stand_on_the_first_frame_that_takes_writes() {
    let (mut store, dir, paths) = frames("first-taking", &["a.NEF", "b.NEF", "c.NEF"], |_| vignetted(-0.4));
    store.close();
    made_newer(&paths[0]);
    assert_eq!(store.open_frames(&paths, |_, _| {}), Joined::Joined);
    assert_eq!(store.path(), Some(paths[1].as_str()), "the panel stands on b, the first frame that takes writes");
    store.apply_at(Command::Step { knob: Knob::Vignette, by: 0.3 }, 0.0);
    assert!((store.settings().vignette.stops + 0.1).abs() < 1e-5, "and shows the step: {}", store.settings().vignette.stops);
    let mut next = store.settings().clone();
    next.vignette.stops = 0.5;
    store.apply_at(Command::Write(Box::new(next)), 5.0);
    store.flush();
    assert!([&paths[1], &paths[2]].iter().all(|p| read(p).vignette.stops == 0.5), "the edit written from b");
    // Twin: the read-only frame first in the folder took none of it.
    assert_eq!(store.live(&paths[0]).map(|s| s.vignette.stops), Some(-0.4));
    // With no frame that takes writes, the step is refused and said.
    assert_eq!(store.open_frames(&paths[..1], |_, _| {}), Joined::Joined);
    store.failure = None;
    assert!(store.apply_at(Command::Step { knob: Knob::Vignette, by: 0.3 }, 10.0).changed.is_empty());
    assert!(store.failure.is_some(), "said");
    let _ = std::fs::remove_dir_all(&dir);
}
