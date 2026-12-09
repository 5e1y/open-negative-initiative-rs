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

    fn kept_white(&self, _: &str, _: &PipelineSettings) -> Option<f32> {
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
    assert_eq!(crate::blocks(Tab::Crop), ["Aspect Ratio", "Straighten", "Rotate & Mirror", "Measuring Window"]);
    assert_eq!(riding(Tab::Crop).map(|m| m.id()), Some("crop.frame"));
    assert_eq!(riding(Tab::Dedust).map(|m| m.id()), Some("dedust.paint"));
    // Twin: the Roll tab holds no mode, so its first block is a parameter's and nothing rides it.
    assert!(crate::blocks(Tab::Roll).first().is_some_and(|b| all().iter().all(|m| m.block() != *b)));
    assert!(riding(Tab::Roll).is_none() && riding(Tab::Colour).is_none());
}

#[test]
fn a_corner_of_the_crop_dragged_holds_its_ratio_about_the_opposite_corner() {
    use oni_settings::frame::AspectRatio;
    use oni_settings::geometry::handles::{self, Handle};
    let scan = (6000.0, 4000.0);
    let mut s = PipelineSettings::rest(ConversionMode::Negative, true);
    s.geometry.ratio = Some(AspectRatio::Square);
    s.geometry.crop = Rect { x: 0.2, y: 0.2, width: 0.4, height: 0.6 };
    let proposed = handles::apply(Handle::BottomRight, s.geometry.crop, (600.0, 400.0), (60.0, 0.0));
    let next = Crop.framed(&s, Handle::BottomRight, proposed, scan).expect("the frame moves");
    let c = next.geometry.crop;
    assert!((c.x - 0.2).abs() < 1e-9 && (c.y + c.height - 0.8).abs() < 1e-9, "{c:?}");
    let px = next.geometry.cropped_pixel_size(scan);
    assert!((px.0 - px.1).abs() < 1e-6, "square: {px:?}");
    assert_eq!(Crop.frame(&next), Some(c));
    // Twin: a drag that ends where it began, on a frame already square, lays nothing.
    assert!(Crop.framed(&next, Handle::Body, c, scan).is_none());
}

#[test]
fn a_ratio_chosen_cuts_the_frame_and_offers_its_other_way_up() {
    let scan = (6000.0, 4000.0);
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    let labels = |s: &PipelineSettings| Crop.choices(s).concat().iter().map(|c| c.label).collect::<Vec<_>>();
    assert!(Crop.choices(&s)[0].iter().any(|c| c.label == "Free" && c.on));
    let four = Crop.choose(&s, "4:3", scan).expect("cut to 4:3");
    let px = four.geometry.cropped_pixel_size(scan);
    assert!((px.0 / px.1 - 4.0 / 3.0).abs() < 1e-6, "{px:?}");
    assert!(labels(&four).contains(&"Vertical"));
    let upright = Crop.choose(&four, "Vertical", scan).expect("stood upright");
    let px = upright.geometry.cropped_pixel_size(scan);
    assert!((px.1 / px.0 - 4.0 / 3.0).abs() < 1e-6, "{px:?}");
    // Twin: a square stands no other way up, and a label no choice holds lays nothing.
    let square = Crop.choose(&s, "1:1", scan).expect("cut square");
    assert!(!labels(&square).contains(&"Vertical"));
    assert!(Crop.choose(&s, "2:1", scan).is_none());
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

#[test]
fn the_film_base_disc_is_drawn_as_wide_as_the_measuring_copy_reads_it() {
    let prefs = Prefs { base_radius: 4.0, brush: 12.0, ..Prefs::default() };
    let side = oni_measure::reader::MEASURE_SIDE;
    let wide = FilmBase.brush(prefs, (6000.0, 4000.0)).expect("a disc");
    assert!((wide - 4.0 * 6000.0 / side).abs() < 1e-9, "{wide}");
    assert_eq!(FilmBase.brush(prefs, (1000.0, 700.0)), Some(4.0));
    assert_eq!(DeDust.brush(prefs, (6000.0, 4000.0)), Some(12.0));
    // Twin: the radius read as scan pixels draws a disc far narrower than the one the pick averages.
    assert!((wide - prefs.base_radius).abs() > 10.0);
}

#[test]
fn the_film_base_block_rests_folded_once_its_base_is_picked() {
    assert_eq!(FilmBase.folds(&on(ConversionMode::Negative, reference(false))), Some(true));
    assert_eq!(FilmBase.folds(&on(ConversionMode::Negative, reference(true))), Some(false));
    let passed = RollReference { awaiting_base: false, base: None, ..reference(true) };
    assert_eq!(FilmBase.folds(&on(ConversionMode::Negative, passed)), Some(false));
    // Twin: a slide's roll offers no pick, so the person's folds decide its blocks.
    assert_eq!(FilmBase.folds(&on(ConversionMode::Positive, reference(false))), None);
    assert_eq!(DeDust.folds(&on(ConversionMode::Negative, reference(false))), None);
}

#[test]
fn the_window_is_proposed_inside_the_crop_held_on_the_photo_and_reset_to_follow_it() {
    let start = PipelineSettings::default();
    assert!(start.geometry.measure_window.is_none(), "twin: no window at first");
    let set = Window.choose(&start, "Set Window", (6000.0, 4000.0)).expect("Set Window proposes a window");
    let proposed = set.geometry.measure_window.expect("a window placed");
    let crop = set.geometry.crop;
    assert!(proposed.x >= crop.x && proposed.x + proposed.width <= crop.x + crop.width + 1e-9, "inside the crop: {proposed:?}");
    assert!(Window.choose(&set, "Set Window", (6000.0, 4000.0)).is_none(), "a placed window is left alone");
    let past = Rect { x: 0.9, y: 0.9, width: 0.5, height: 0.5 };
    let held = Window.framed(&set, Handle::Body, past, (6000.0, 4000.0)).expect("dragged").geometry.measure_window.unwrap();
    assert!(held.x + held.width <= 1.0 && held.y + held.height <= 1.0, "held on the photo: {held:?}");
    assert!(Window.rest(&set, "Aspect Ratio").is_none(), "twin: another block's reset leaves it");
    assert!(Window.rest(&set, WINDOW).expect("its block's reset").geometry.measure_window.is_none(), "its reset lets it follow the crop");
}
