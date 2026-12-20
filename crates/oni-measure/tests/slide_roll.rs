//! Prepare the Roll: one window laid on every slide; a negative roll still combines into one reference, its base read
//! on its passes composed.

use oni_measure::key::{self, Decoded, Measurer};
use oni_measure::truncate::Stage;
use oni_measure::{pipette, roll};
use oni_settings::cg::{Point, Rect};
use oni_settings::frame::RgbPasses;
use oni_settings::{ConversionMode, PipelineSettings};

const SIDE: (u32, u32) = (300, 200);
const EXPOSURES: [f32; 3] = [0.5, 1.0, 1.8];
/// Inside the bright border every frame carries, so a window there never sees it.
const WINDOW: Rect = Rect { x: 0.25, y: 0.25, width: 0.5, height: 0.5 };

/// A warm frame: a ramp at `exposure` inside a near-white border a fifth of each side wide.
fn frame(exposure: f32, bordered: bool) -> Vec<[f32; 4]> {
    let (w, h) = SIDE;
    (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
            let edge = !(0.2..0.8).contains(&x) || !(0.2..0.8).contains(&y);
            if bordered && edge {
                return [0.97, 0.97, 0.97, 1.0];
            }
            let v = exposure * (0.04 + 0.4 * (x + y) / 2.0);
            [v, 0.8 * v, 0.6 * v, 1.0]
        })
        .collect()
}

/// Each path names its frame: `f<i>` bordered, `bare<i>` without the border.
fn measurer() -> Option<Measurer> {
    let graph = oni_graph::Graph::new().ok()?;
    Some(Measurer::new(
        graph,
        Box::new(|path, _| {
            let name = path.to_string_lossy();
            let i: usize = name.trim_start_matches(char::is_alphabetic).parse().unwrap();
            let pixels = frame(EXPOSURES[i], name.starts_with('f'));
            Ok(Decoded { width: SIDE.0, height: SIDE.1, pixels, full_width: f64::from(SIDE.0) })
        }),
        Box::new(|_: &std::path::Path, s: &PipelineSettings| format!("{:?}", s.mode)),
    ))
}

fn alike(s: &PipelineSettings) -> bool {
    s.levels.red == s.levels.green && s.levels.green == s.levels.blue
}

#[test]
fn a_negative_roll_of_the_same_frames_still_combines_into_one_reference_and_carries_no_gain() {
    let Some(m) = measurer() else { return eprintln!("no GPU adapter: the negative roll is not exercised") };
    let film = ConversionMode::Negative;
    let rest = PipelineSettings::rest(film, false);
    let jobs: Vec<roll::Job> = (0..3)
        .map(|i| roll::Job { path: format!("f{i}"), before: rest.clone(), start: roll::start(&rest, film, WINDOW, None, 0.0) })
        .collect();
    let measured: Vec<_> = jobs.iter().filter_map(|j| m.with(&j.path, &j.start, |r, copy| key::roll_measured(r, copy, &j.path, &j.start))).collect();
    let reference = roll::combined(&measured, film, None).expect("the roll reads");
    let frames: Vec<PipelineSettings> = jobs.iter().map(|j| oni_core::balance::written(&reference, &j.start)).collect();
    let ids: Vec<_> = frames.iter().map(|s| s.roll_reference.as_ref().map(|r| r.id)).collect();
    assert!(ids.iter().all(|id| *id == Some(reference.id)), "{ids:?}");
    assert!(frames.iter().all(|s| s.levels == frames[0].levels), "one roll, one set of windows");
    // No channel is moved onto another's: the windows alone differ by channel.
    assert_eq!(reference.stops, [0.0; 3]);
    // Twin: the channels' own densities differ, so their windows are not one.
    assert!(!alike(&frames[0]), "{:?}", frames[0].levels);
}

#[test]
fn the_roll_s_window_is_laid_whole_on_frames_of_different_crops() {
    let crops = [Rect::new(0.0, 0.0, 1.0, 1.0), Rect::new(0.1, 0.05, 0.8, 0.9)];
    let laid: Vec<PipelineSettings> = crops
        .iter()
        .map(|crop| {
            let mut before = PipelineSettings::rest(ConversionMode::Positive, true);
            before.geometry.crop = *crop;
            roll::slide(&before, WINDOW, None, 0.0)
        })
        .collect();
    assert!(laid.iter().all(|s| s.geometry.measure_window == Some(WINDOW)), "the same window in the scan's fractions");
    assert_eq!(laid.iter().map(|s| s.geometry.crop).collect::<Vec<_>>(), crops, "each frame keeps its crop");
    // Twin: seen from inside each crop the window differs, so a window copied in crop space would move.
    assert_ne!(laid[0].geometry.measure_window_in_crop(), laid[1].geometry.measure_window_in_crop());
}

/// A uniform frame decoded as the app decodes it: `grey` reads grey on any settings; any other file
/// reads grey on its passes composed or at a slide's 5500 K, warm alone at a negative's 5000 K.
fn decoding() -> Option<Measurer> {
    let graph = oni_graph::Graph::new().ok()?;
    Some(Measurer::new(
        graph,
        Box::new(|path, s: &PipelineSettings| {
            let grey = path.to_string_lossy() == "grey" || s.rgb_passes.is_some() || s.mode == ConversionMode::Positive;
            let pixel = if grey { [0.6, 0.6, 0.6, 1.0] } else { [0.6, 0.45, 0.3, 1.0] };
            Ok(Decoded { width: SIDE.0, height: SIDE.1, pixels: vec![pixel; (SIDE.0 * SIDE.1) as usize], full_width: f64::from(SIDE.0) })
        }),
        Box::new(|_: &std::path::Path, s: &PipelineSettings| format!("{:?} {}", s.mode, s.rgb_passes.is_some())),
    ))
}

/// The base read as it once was: decoded on one settings, read on another.
fn split(m: &Measurer, path: &str, decoded: &PipelineSettings, start: &PipelineSettings) -> Option<[f32; 3]> {
    let centre = Point::new(0.5, 0.5);
    m.with(path, decoded, |r, copy| {
        let plane = r.plane(copy, &key::bare(start), Stage::Levels)?;
        pipette::read(&plane, centre, 4.0).map(|x| x.fractions)
    })
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max)
}

#[test]
fn a_base_picked_on_a_lead_is_read_on_its_passes_composed() {
    let Some(m) = decoding() else { return eprintln!("no GPU adapter: the base's decode is not exercised") };
    let film = ConversionMode::Negative;
    let before = PipelineSettings::rest(film, false);
    // The measure lays the lead's passes on its start, which its sidecar does not yet name.
    let mut start = roll::start(&before, film, WINDOW, None, 0.0);
    start.rgb_passes = Some(RgbPasses { red: "lead".into(), green: "g".into(), blue: "b".into(), registration: None });
    let composed = m.base("grey", &roll::start(&before, film, WINDOW, None, 0.0), Point::new(0.5, 0.5), 4.0).expect("the base reads");
    let base = m.base("lead", &start, Point::new(0.5, 0.5), 4.0).expect("the base reads");
    assert!(apart(base, composed) < 1e-4, "{base:?} against {composed:?}");
    // Twin: decoded on the lead alone, as its sidecar names no passes, the base is another colour.
    let alone = split(&m, "lead", &before, &start).expect("the base reads");
    assert!(apart(alone, composed) > 0.01, "{alone:?} against {composed:?}");
}
