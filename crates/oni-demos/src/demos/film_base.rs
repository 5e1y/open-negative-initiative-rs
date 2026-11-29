//! Colour › Film Base: a roll measured without its bare film, its blacks read off its frames; the hand presses Pick, the
//! loupe follows it over the photo, and its click on the bare film lays every black on the film's own zero.

use oni_measure::{key, roll};
use oni_settings::cg::Point;
use oni_settings::{ConversionMode, PipelineSettings};
use oni_settings::cg::Rect;
use slint_interpreter::Value;

use super::Picture;
use super::gesture::{States, away};
use crate::track::{Presses, Track};
use crate::encode::Tuning;
use crate::film::{Demo, Hand};
use crate::photo::Photo;
use crate::stage::{SCALE, Stage};

/// The billiard table of the Leica M6 roll, its scan holding the film's edge and its sprocket holes.
const SOURCE: &str = "/Volumes/T7/oni-test/Photos/P1073620.RW2";
/// The scan's width over its height.
const ASPECT: f64 = 1.5;
/// Its lower left part, a crop counting from the bottom: the felt over the bare film between the picture and the holes.
const CORNER: Rect = Rect { x: 0.05, y: 0.0, width: 0.45, height: 0.4 };
/// The bare film picked between two holes, on the scan with y down.
const PICK: (f64, f64) = (0.25, 0.958);
/// The picker's disc on the card, in points, and the loupe's cut of the picture, in its pixels.
const DISC: f32 = 6.0;
const CUT: f32 = 40.0;
/// The hand presses Pick, then picks on the bare film, and rests.
const PRESS: f32 = 0.9;
const CLICK: f32 = 2.6;
const HOME: f32 = 4.3;

pub struct FilmBase {
    settings: PipelineSettings,
    path: Track<(f32, f32)>,
    presses: Presses,
    states: States,
}

impl Default for FilmBase {
    fn default() -> Self {
        Self::new()
    }
}

impl FilmBase {
    pub fn new() -> FilmBase {
        FilmBase { settings: PipelineSettings::rest(ConversionMode::Negative, true), path: Track::default(), presses: Presses::default(), states: States::default() }
    }

    /// The photograph on a roll of its own measured without the base, then on the bare film read where the hand picks,
    /// both by the app's own measure and arithmetic.
    fn rolls(&self) -> Result<(PipelineSettings, PipelineSettings), String> {
        let s = &self.settings;
        let path = SOURCE.to_string();
        let mut start = roll::start(s, s.mode, Rect::new(0.1, 0.1, 0.8, 0.8), None, 0.0);
        start.inverted_source = false;
        let m = oni_app::measuring::measurer().ok_or("no measurer")?;
        let frame = m.with(&path, &start, |r, copy| key::roll_measured(r, copy, &path, &start)).ok_or("the photograph measured nothing")?;
        let awaiting = roll::combined(&[frame], s.mode, None).ok_or("no roll")?;
        let picked = m.base(&path, &start, Point::new(PICK.0, PICK.1), oni_measure::roll::BASE_RADIUS).ok_or("no bare film read")?;
        let based = roll::rebased(&awaiting, picked, s.mode);
        let on = |r: &oni_settings::frame::RollReference| {
            let mut out = oni_core::balance::written(r, s);
            out.geometry.crop = CORNER;
            out
        };
        Ok((on(&awaiting), on(&based)))
    }

    /// Where the pick lies on the card: the crop's fractions, its sides cut as the cover cuts them about the centre.
    fn on_card(stage: &Stage) -> (f32, f32) {
        let (x, y, w, h) = (stage.number("photo-x"), stage.number("photo-y"), stage.number("photo-width"), stage.number("photo-height"));
        let (crop, card) = ((CORNER.width * ASPECT) / CORNER.height, f64::from(w) / f64::from(h));
        // The share of the crop's width and height the card shows: a wider card cuts top and bottom, a narrower the sides.
        let shown = ((card / crop).min(1.0), (crop / card).min(1.0));
        let fx = (PICK.0 - CORNER.x) / CORNER.width;
        let fy = (PICK.1 - (1.0 - CORNER.y - CORNER.height)) / CORNER.height;
        (x + w * (0.5 + (fx - 0.5) / shown.0) as f32, y + h * (0.5 + (fy - 0.5) / shown.1) as f32)
    }
}

impl Demo for FilmBase {
    fn topic(&self) -> &'static str {
        "film-base"
    }

    fn component(&self) -> &'static str {
        "PhotoPick"
    }

    fn seconds(&self) -> f32 {
        4.8
    }

    fn source(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(SOURCE)
    }

    fn worded(&self) -> bool {
        true
    }

    /// The loupe magnifies the grain, which the default packing would carry past the ceiling.
    fn tuning(&self) -> Tuning {
        Tuning { tolerance: 26, colours: 48 }
    }

    fn prepare(&mut self, stage: &Stage, photo: &mut Photo) -> Result<(), String> {
        let (w, h) = Picture::of(stage).pixels();
        let (before, after) = self.rolls()?;
        self.states.pictures = vec![photo.cover(&before, w, h)?, photo.cover(&after, w, h)?];
        let aim = Self::on_card(stage);
        stage.set("pick-x", Value::Number(f64::from(aim.0)));
        stage.set("pick-y", Value::Number(f64::from(aim.1)));
        stage.set("pick-diameter", Value::Number(f64::from(DISC)));
        let key = (stage.number("key-x"), stage.number("key-y"));
        // The key pressed, then the loupe over the picture's middle, down to the bare film, and away.
        let middle = (stage.number("photo-x") + stage.number("photo-width") * 0.45, stage.number("photo-y") + stage.number("photo-height") * 0.45);
        let off = away(key);
        self.path = Track::from(off).hold(PRESS - 0.6).to(PRESS, key).hold(PRESS + 0.3).to(PRESS + 0.8, middle).hold(CLICK - 0.7).to(CLICK, aim).hold(CLICK + 0.4).to(HOME, off);
        self.presses = Presses(vec![(PRESS + 0.1, PRESS + 0.22), (CLICK + 0.1, CLICK + 0.22)]);
        self.states.show(stage, 0)
    }

    fn hand(&self, t: f32) -> Hand {
        Hand { at: self.path.at(t), down: self.presses.down(t) }
    }

    fn pose(&mut self, t: f32, stage: &Stage, _photo: &mut Photo) -> Result<(), String> {
        let picked = t >= CLICK + 0.1;
        let armed = t >= PRESS + 0.1 && !picked;
        stage.set("armed", Value::Bool(armed));
        stage.set("picked", Value::Bool(picked));
        // The loupe while armed and over the photo: the picture's pixels about the hand, four times their size.
        let at = self.hand(t).at;
        let (x, y, w, h) = (stage.number("photo-x"), stage.number("photo-y"), stage.number("photo-width"), stage.number("photo-height"));
        let over = armed && at.0 >= x && at.0 <= x + w && at.1 >= y && at.1 <= y + h;
        stage.set("loupe-shown", Value::Bool(over));
        if over {
            let (px, py) = ((at.0 - x) * SCALE, (at.1 - y) * SCALE);
            let cut = [px - CUT / 2.0, py - CUT / 2.0, CUT, CUT].map(|v| Value::Number(f64::from(v.round())));
            stage.set("loupe-cut", Value::Model(slint::ModelRc::new(slint::VecModel::from(cut.to_vec()))));
            stage.set("loupe-x", Value::Number(f64::from(at.0)));
            stage.set("loupe-y", Value::Number(f64::from(at.1)));
            stage.set("loupe-disc", Value::Number(f64::from(DISC * 160.0 / (CUT / SCALE))));
        }
        self.states.show(stage, usize::from(picked))
    }
}
