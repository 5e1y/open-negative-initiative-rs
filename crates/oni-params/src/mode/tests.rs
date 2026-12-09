use super::*;
use oni_core::balance::Outcome;
use oni_settings::ConversionMode;
use oni_settings::id::Id;

fn at(x: f64, y: f64) -> Gesture {
    Gesture { points: vec![Point::new(x, y)], scan: (6000.0, 4000.0) }
}

/// Eyes that see one bare film wherever they read, and nothing else.
struct Bare(Option<[f32; 3]>);

impl Eyes for Bare {
    fn balance(&self, _: &str, _: &PipelineSettings) -> Option<Outcome> {
        None
    }

    fn kept_balance(&self, _: &str, _: &PipelineSettings) -> Option<Outcome> {
        None
    }

    fn white_point(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
        None
    }

    fn base(&self, _: &str, start: &PipelineSettings, _: Point, _: f64) -> Option<[f32; 3]> {
        // The base is read on the roll's measure, never on the photo's own levels.
        assert!(start.geometry.measure_window.is_some() && !start.inverted_source);
        self.0
    }
}

fn reference(awaiting: bool) -> RollReference {
    RollReference {
        id: Id::new(),
        stops: [-1.05, -0.05, 1.09],
        black: [0.36, 0.35, 0.32],
        white: [0.72, 0.75, 0.85],
        base: (!awaiting).then_some([0.36, 0.35, 0.32]),
        median: None,
        awaiting_base: awaiting,
        camera_channels: false,
    }
}

fn on(mode: ConversionMode, reference: RollReference) -> PipelineSettings {
    PipelineSettings { roll_reference: Some(reference), ..PipelineSettings::rest(mode, true) }
}

#[test]
fn every_mode_has_its_own_key_and_sits_first_in_its_tab() {
    let mut ids: Vec<&str> = all().iter().map(|m| m.id()).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    assert_eq!(crate::blocks(Tab::Colour).first(), Some(&"Film Base"));
    // Twin: the Crop tab holds no mode, so its first block is a parameter's.
    assert_ne!(crate::blocks(Tab::Crop).first(), Some(&"Film Base"));
}

#[test]
fn a_negative_roll_prepared_without_its_base_waits_on_the_pick() {
    let waiting = on(ConversionMode::Negative, reference(true));
    assert!(FilmBase.offered(&waiting) && FilmBase.awaited(&waiting));
    let picked = on(ConversionMode::Negative, reference(false));
    assert!(FilmBase.offered(&picked) && !FilmBase.awaited(&picked));
    // Twin: a slide's roll reads its white, not a bare film.
    assert!(!FilmBase.offered(&on(ConversionMode::Positive, reference(true))));
    assert!(FilmBase.offered(&on(ConversionMode::Monochrome, reference(true))));
}

#[test]
fn a_base_read_lays_its_roll_rebased_on_it() {
    let s = on(ConversionMode::Negative, reference(true));
    let bare = [0.34, 0.35, 0.30];
    let picked = FilmBase.read(&Bare(Some(bare)), "photo", &s, &at(0.5, 0.99), Prefs::default()).expect("a reading");
    let Some(Laying::Roll(r)) = FilmBase.lay(&picked, &s) else { panic!("a roll laid") };
    assert!(!r.awaiting_base);
    let shifted = [0, 1, 2].map(|c| bare[c] + oni_measure::auto_levels::shift(r.stops[c], s.mode));
    assert_eq!(r.base, Some(shifted));
    assert_eq!(r.black.map(|b| (b * 1e4).round()), shifted.map(|b| (b * 1e4).round()));
    // Twin: another bare film lays another black.
    let other = FilmBase.read(&Bare(Some([0.40, 0.35, 0.30])), "photo", &s, &at(0.5, 0.99), Prefs::default()).expect("a reading");
    let Some(Laying::Roll(o)) = FilmBase.lay(&other, &s) else { panic!("a roll laid") };
    assert!((o.black[0] - r.black[0]).abs() > 0.05);
    assert_eq!(FilmBase.read(&Bare(None), "photo", &s, &at(0.5, 0.5), Prefs::default()), None);
}

#[test]
fn the_pass_key_lets_the_roll_go_on_with_the_blacks_its_frames_read() {
    let s = on(ConversionMode::Negative, reference(true));
    let Some(Laying::Roll(r)) = FilmBase.passed(&s) else { panic!("a roll laid") };
    assert!(!r.awaiting_base && r.base.is_none());
    assert_eq!(r.black, reference(true).black);
    // Twin: a roll whose base is picked has nothing to pass.
    assert_eq!(FilmBase.passed(&on(ConversionMode::Negative, reference(false))), None);
}

#[test]
fn a_stroke_lays_its_corrections_on_the_scan_and_a_press_a_dot() {
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    let prefs = Prefs { brush: 12.0, ..Prefs::default() };
    let dot = DeDust.read(&Bare(None), "photo", &s, &at(0.4, 0.6), prefs).expect("a dot");
    let Some(Laying::Photo(next)) = DeDust.lay(&dot, &s) else { panic!("the photo laid") };
    assert_eq!(next.corrections.len(), s.corrections.len() + 1);
    let c = next.corrections.last().expect("a correction");
    assert_eq!((c.stroke.len(), c.radius), (2, 12.0));
    assert!((c.stroke[0].x - 0.4).abs() < 1e-9 && (c.stroke[0].y - 0.6).abs() < 1e-9);
    // A stroke across a fifth of the scan spans far more than a patch covers: it is cut into parts of one gesture.
    let long = Gesture { points: (0..=200).map(|i| Point::new(0.3 + f64::from(i) * 0.001, 0.5)).collect(), scan: (6000.0, 4000.0) };
    let painted = DeDust.read(&Bare(None), "photo", &s, &long, prefs).expect("a stroke");
    let Some(Laying::Photo(cut)) = DeDust.lay(&painted, &s) else { panic!("the photo laid") };
    let parts = &cut.corrections[s.corrections.len()..];
    assert!(parts.len() > 3 && parts.iter().all(|p| p.gesture.is_some() && p.gesture == parts[0].gesture));
    // Twin: the film base's reading lays nothing on the photo's strokes.
    assert_eq!(DeDust.lay(&Picked::Base([0.3; 3]), &s), None);
}
