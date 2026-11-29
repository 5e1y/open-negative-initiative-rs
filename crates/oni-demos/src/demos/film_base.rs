//! Colour › Film Base: a roll measured without its bare film, its blacks read off its frames; the hand clicks the bare
//! film along the scan's edge, the picker's disc lands there, and every black lies on the film's own zero.

use oni_measure::{auto_levels, key, roll};
use oni_settings::PipelineSettings;
use oni_settings::cg::Rect;
use slint_interpreter::Value;

use super::Picture;
use super::gesture::{Clicks, States};
use crate::film::{Demo, Hand};
use crate::photo::{self, Photo};
use crate::stage::Stage;

/// The scan's bottom-left corner, a crop counting from the bottom, where its bare film runs along the edge; the point
/// picked on that strip, in fractions of the corner as the card shows it.
const CORNER: Rect = Rect { x: 0.0, y: 0.0, width: 0.3, height: 0.3 };
const PICK: (f64, f64) = (0.4, 0.988);
/// The picker's disc on the card, in points.
const DISC: f32 = 14.0;
const CLICK: f32 = 1.4;
const HOME: f32 = 3.6;

pub struct FilmBase {
    settings: PipelineSettings,
    clicks: Option<Clicks>,
    states: States,
}

impl Default for FilmBase {
    fn default() -> Self {
        Self::new()
    }
}

impl FilmBase {
    pub fn new() -> FilmBase {
        FilmBase { settings: photo::base(), clicks: None, states: States::default() }
    }

    /// The photograph on its roll as measured without the base, then on the base its sidecar holds, the frame's own
    /// tails measured by the app's measure.
    fn rolls(&self) -> Result<(PipelineSettings, PipelineSettings), String> {
        let s = &self.settings;
        let stored = s.roll_reference.clone().ok_or("the photograph stands on no roll")?;
        let base = stored.base.ok_or("the photograph's roll holds no base")?;
        let path = photo::source().to_string_lossy().into_owned();
        let window = s.geometry.measure_window.unwrap_or(s.geometry.crop);
        let mut start = roll::start(s, s.mode, window, None, s.capture_stops);
        start.inverted_source = false;
        let m = oni_app::measuring::measurer().ok_or("no measurer")?;
        let frame = m.with(&path, &start, |r, copy| key::roll_measured(r, copy, &path, &start)).ok_or("the photograph measured nothing")?;
        let awaiting = roll::combined(&[frame], s.mode, None).ok_or("no roll")?;
        // The bare film as read, before the stored roll's gains moved it.
        let picked = [0, 1, 2].map(|c| base[c] - auto_levels::shift(stored.stops[c], s.mode));
        let based = roll::rebased(&awaiting, picked, s.mode);
        let on = |r: &oni_settings::frame::RollReference| {
            let mut out = oni_core::balance::written(r, s);
            out.geometry.crop = CORNER;
            out
        };
        Ok((on(&awaiting), on(&based)))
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
        4.4
    }

    fn prepare(&mut self, stage: &Stage, photo: &mut Photo) -> Result<(), String> {
        let (w, h) = Picture::of(stage).pixels();
        let (before, after) = self.rolls()?;
        self.states.pictures = vec![photo.cover(&before, w, h)?, photo.cover(&after, w, h)?];
        let aim = (stage.number("photo-x") + stage.number("photo-width") * PICK.0 as f32, stage.number("photo-y") + stage.number("photo-height") * PICK.1 as f32);
        stage.set("pick-x", Value::Number(f64::from(aim.0)));
        stage.set("pick-y", Value::Number(f64::from(aim.1)));
        stage.set("pick-diameter", Value::Number(f64::from(DISC)));
        self.clicks = Some(Clicks::at(&[(CLICK, aim)], HOME));
        self.states.show(stage, 0)
    }

    fn hand(&self, t: f32) -> Hand {
        self.clicks.as_ref().expect("prepared").hand(t)
    }

    fn pose(&mut self, t: f32, stage: &Stage, _photo: &mut Photo) -> Result<(), String> {
        let picked = t >= CLICK + 0.1;
        stage.set("picked", Value::Bool(picked));
        self.states.show(stage, usize::from(picked))
    }
}
