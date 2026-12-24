//! The measuring window: where a photo's lights and its automatic keys are read, found on its scan as it opens, shown and
//! moved over the photo in the editor, and proposed for a whole roll before its measure.

use crate::roll::{Photo, Reader, Window, filmed, kept, reference};
use crate::{Core, Done, State, failed};
use oni_core::command::Command;
use oni_engine::prepare::window_found::{self, Scanned};
use oni_i18n::tr;
use oni_settings::PipelineSettings;
use oni_settings::cg::Rect;
use oni_settings::frame::RollReference;
use oni_settings::geometry::{absolute, relative};
use std::sync::MutexGuard;

/// `s`'s measuring window on the photo as shown, cut to it; none on a photo no film holds.
pub(crate) fn shown(s: &PipelineSettings) -> Option<Window> {
    reference(s)?;
    let seen = relative(s.geometry.measure_window?, s.geometry.crop);
    let (left, low) = (seen.x.max(0.0), seen.y.max(0.0));
    let (right, high) = ((seen.x + seen.width).min(1.0), (seen.y + seen.height).min(1.0));
    Some(of(Rect { x: left, y: low, width: right - left, height: high - low }))
}

/// The window found for the photo at `path` of `scanned` where it holds a film and was never given one.
pub(crate) fn missing(path: &str, s: &PipelineSettings, scanned: &Scanned) -> Option<Rect> {
    reference(s).filter(|_| s.geometry.measure_window.is_none()).map(|_| scanned.window(path, &s.geometry))
}

/// `s` read in its own window, else in the one its picture is found in on the photo at `path` of `scanned`.
pub(crate) fn windowed(path: &str, s: &PipelineSettings, scanned: &Scanned) -> PipelineSettings {
    let mut s = s.clone();
    if s.geometry.measure_window.is_none() {
        s.geometry.measure_window = Some(scanned.window(path, &s.geometry));
    }
    s
}

/// The format a film was exposed at, the camera's gate, which the hand may say before a roll is prepared.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilmFormat {
    /// 24 by 36 mm.
    Full,
    /// 18 by 24 mm.
    Half,
    SixFourFive,
    /// 6 by 6, and any other square.
    SixSix,
    SixSeven,
    SixNine,
    /// 24 by 65 mm.
    Panoramic,
}

impl FilmFormat {
    /// The gate's long side over its short one, in millimetres.
    fn ratio(self) -> f32 {
        let (long, short) = match self {
            FilmFormat::Full => (36.0, 24.0),
            FilmFormat::Half => (24.0, 18.0),
            FilmFormat::SixFourFive => (56.0, 41.5),
            FilmFormat::SixSix => (56.0, 56.0),
            FilmFormat::SixSeven => (69.0, 56.0),
            FilmFormat::SixNine => (84.0, 56.0),
            FilmFormat::Panoramic => (65.0, 24.0),
        };
        long / short
    }
}

/// The engine's rectangle, its origin at the lower left, as the screen lays it, and back.
fn of(r: Rect) -> Window {
    Window { x: r.x, y: 1.0 - r.y - r.height, width: r.width, height: r.height }
}

pub(crate) fn area(w: &Window) -> Rect {
    Rect { x: w.x, y: 1.0 - w.y - w.height, width: w.width, height: w.height }
}

#[uniffi::export]
impl Core {
    /// The open roll's format as the hand says it, none leaving each picture found by itself: the windows not laid yet are
    /// found on it, those laid stay. Another roll opened starts with none.
    pub fn set_format(&self, format: Option<FilmFormat>) {
        let ratio = format.map(FilmFormat::ratio);
        let scanned = {
            let mut own = self.scanned.lock().unwrap_or_else(|e| e.into_inner());
            if own.format == ratio {
                return;
            }
            own.format = ratio;
            own.clone()
        };
        self.behind.windows(&scanned);
    }

    /// The window the open roll's pictures hold, proposed before its measure, read off its photos' previews; none for a
    /// roll with no photo. The flat-field is left out.
    pub fn found_window(&self) -> Option<Window> {
        let photos: Vec<_> = {
            let st = self.lock();
            let flat = self.flat_field(&st);
            st.photos.iter().enumerate().filter(|(i, _)| Some(*i) != flat).map(|(_, p)| p.clone()).collect()
        };
        let turned: Vec<_> = photos.into_iter().map(|p| (kept(&p).geometry, p)).map(|(g, p)| (p, g)).collect();
        window_found::shared(&self.scanned().windows(&turned)).map(of)
    }

    /// The open photo measured inside `window`, on the photo as shown: a single photo's lights are read again there and its
    /// whites placed on them, and each automatic key it stands on reads it again, one step.
    pub fn set_window(&self, window: Window) -> Done<Photo> {
        let st = self.lock();
        let (path, mut s) = (st.path()?, st.settings().clone());
        reference(&s).ok_or_else(|| failed(tr("This photo has no film to place its whites on.")))?;
        s.geometry.measure_window = Some(absolute(area(&window), s.geometry.crop));
        self.lay_window(st, &path, s)
    }

    /// The open photo's window back where its picture was found on its scan.
    pub fn reset_window(&self) -> Done<Photo> {
        let st = self.lock();
        let (path, mut s) = (st.path()?, st.settings().clone());
        s.geometry.measure_window = None;
        s.geometry.measure_window = missing(&path, &s, &self.scanned());
        self.lay_window(st, &path, s)
    }
}

impl Core {
    /// The open photo at `path` on `s`, its window moved: what was read through the last one read again, one step.
    fn lay_window<'a>(&'a self, mut st: MutexGuard<'a, State>, path: &str, mut s: PipelineSettings) -> Done<Photo> {
        if s.geometry.measure_window == st.settings().geometry.measure_window {
            return st.photo();
        }
        let keys: Vec<_> = oni_params::automations().filter(|a| a.serves(&s) && a.shown(&s)).collect();
        let mut roll = None;
        if let Some(r) = filmed(&s).filter(|r| !r.awaiting_base).cloned() {
            // Read through the window left, the photo's own reading is made again.
            let mut to = RollReference { own: None, ..r.clone() };
            if st.stands_alone() {
                to = st.lit(to, &s, &self.scanned())?;
            } else if r.lights.is_some() {
                // A measured roll's lights are its photos' own: the photo moved, they are combined again.
                let (again, read) = self.roll_read(st, &s, r.spreads.is_some(), |_| (), || true)?;
                st = again;
                if st.path()? != path {
                    return st.photo();
                }
                to = oni_measure::roll::measured_on(&RollReference { spreads: read.spreads, ..to }, &read, r.whites, s.mode);
            }
            let to = oni_measure::span::placed(crate::roll::own::read(path, &s, to, &self.scanned()));
            s = oni_core::balance::carried(&to, &s);
            roll = (!st.stands_alone() && r.lights.is_some()).then_some(to);
        }
        for key in keys {
            if let Some(found) = key.read(&Reader, path, &s) {
                s = key.lay(&found, &s);
            }
        }
        match roll {
            Some(to) => self.laid_on_roll(&mut st, |st| st.lay_moved(to.id, &to, &s, None, oni_i18n::marked("Measuring Window")))?,
            None => {
                st.store.apply(Command::Write(Box::new(s)));
                let refused = st.store.flush();
                if let Some(why) = st.store.failure.take().or(refused) {
                    return Err(failed(why));
                }
            }
        }
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::frame::Lights;
    use std::path::Path;

    /// A single negative shot in its holder opens with its window on its picture; moved off its brightest part it reads less
    /// light there, one step, and a reset puts it back.
    #[test]
    fn a_window_is_found_as_the_photo_opens_and_moved_reads_its_lights_again() {
        let Some((root, core)) = crate::roll::tests::roll("window", 0, None) else { return crate::skipped("SKIPPED the window: no device") };
        let path = |p: &Path| p.to_string_lossy().into_owned();
        let negative = root.join("dcim").join("W.png");
        std::fs::create_dir_all(negative.parent().unwrap()).unwrap();
        // The holder 12 pixels in, the bare film 14 more, the picture denser toward its right.
        image::RgbImage::from_fn(600, 400, |x, y| {
            let from_edge = x.min(y).min(599 - x).min(399 - y);
            match from_edge {
                0..12 => image::Rgb([0, 0, 0]),
                12..26 => image::Rgb([214, 140, 96]),
                _ => image::Rgb([(190 - x / 5) as u8, (120 - x / 8) as u8, (80 - x / 12) as u8]),
            }
        })
        .save(&negative)
        .unwrap();
        core.open_photos(path(&root.join("support").join("Photos")), vec![path(&negative)]).expect("a loose negative");
        core.ask_photo(0);
        let found = core.open_photo(0).expect("opened").window.expect("a window");
        let edges = [found.x * 600.0, found.y * 400.0, (1.0 - found.x - found.width) * 600.0, (1.0 - found.y - found.height) * 400.0];
        assert!(edges.iter().all(|e| (25.5..34.0).contains(e)), "on the picture's edge: {edges:?}");
        core.pick_base(0.5, 0.05).expect("a pick on the bare film");
        let lights = || match core.lock().settings().roll_reference.as_ref().and_then(|r| r.lights) {
            Some(Lights::At(l)) => l,
            other => panic!("no light of its own: {other:?}"),
        };
        let (whole, kept) = (lights(), core.lock().settings().clone());
        let left = Window { x: 0.1, y: 0.2, width: 0.3, height: 0.5 };
        let moved = core.set_window(left).expect("moved").window.unwrap();
        assert!([moved.x - left.x, moved.y - left.y, moved.width - left.width, moved.height - left.height].iter().all(|d| d.abs() < 1e-9), "{moved:?}");
        let part = lights();
        assert!((0..3).all(|c| part[c] < whole[c] - 0.01), "{part:?} for {whole:?}");
        // Twin: laid where it already stands, nothing is read nor recorded.
        core.set_window(left).unwrap();
        core.undo();
        assert_eq!(*core.lock().settings(), kept, "one step took the window and its lights back");
        core.set_window(left).unwrap();
        assert_eq!(core.reset_window().expect("reset").window, Some(found));
        assert_eq!(lights(), whole);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The roll's window is its photos' pictures', and a roll with no edge to find proposes none.
    #[test]
    fn a_roll_s_window_is_found_on_its_previews() {
        let Some((root, core)) = crate::roll::tests::roll("window-roll", 3, None) else { return crate::skipped("SKIPPED the roll's window: no device") };
        // Twin: these scans are cropped to their pictures.
        let cropped = core.found_window();
        let folder = root.join("held");
        std::fs::create_dir_all(&folder).unwrap();
        for i in 0..3u32 {
            image::RgbImage::from_fn(600, 400, |x, y| match x.min(y).min(599 - x).min(399 - y) {
                0..12 => image::Rgb([0, 0, 0]),
                12..26 => image::Rgb([214, 140, 96]),
                _ => image::Rgb([(150 - x / 5 - i * 5) as u8, (90 - x / 9) as u8, (60 - y / 12) as u8]),
            })
            .save(folder.join(format!("H{i}.png")))
            .unwrap();
        }
        core.open_roll(folder.to_string_lossy().into_owned()).expect("a roll");
        let held = core.found_window().expect("found");
        assert!(held.x * 600.0 > 25.5 && held.width > 0.8, "{held:?}");
        assert!(cropped.is_none_or(|w| w.x < held.x), "{cropped:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A format told finds each window not laid yet on it, leaves one laid where it stands, and goes with its roll.
    #[test]
    fn a_format_told_holds_for_its_roll_alone() {
        let Some((root, core)) = crate::roll::tests::roll("window-format", 0, None) else { return crate::skipped("SKIPPED the format: no device") };
        let folder = |name: &str| root.join(name).to_string_lossy().into_owned();
        // Two half frames that all but touch, read as one picture until their format is told.
        let halves = |x: u32, y: u32| (40..410).contains(&y) && ((40..318).contains(&x) || (322..600).contains(&x));
        for name in ["one", "other"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
            image::RgbImage::from_fn(640, 450, |x, y| {
                let grain = (x * 7919 + y * 104_729) % 90;
                match x.min(y).min(639 - x).min(449 - y) {
                    0..12 => image::Rgb([5; 3]),
                    _ if halves(x, y) => image::Rgb([(60 + grain) as u8, (30 + grain) as u8, (20 + grain / 2) as u8]),
                    _ => image::Rgb([219, 158, 120]),
                }
            })
            .save(root.join(name).join("H.png"))
            .unwrap();
        }
        core.open_roll(folder("one")).expect("a roll");
        let whole = core.found_window().expect("found");
        core.set_format(Some(FilmFormat::Half));
        let half = core.found_window().expect("found on its format");
        assert!(half.width < 0.6 && whole.width > 0.7, "{half:?} of {whole:?}");
        let mut laid = PipelineSettings::default();
        laid.geometry.measure_window = Some(Rect { x: 0.2, y: 0.2, width: 0.3, height: 0.3 });
        assert_eq!(windowed(&folder("one/H.png"), &laid, &core.scanned()).geometry, laid.geometry, "a window laid stays");
        core.open_roll(folder("one")).expect("the same roll again");
        assert_eq!(core.found_window(), Some(half), "the roll opened again keeps its format");
        // Twin: another roll starts with none.
        core.open_roll(folder("other")).expect("another roll");
        assert_eq!(core.found_window(), Some(whole));
        let _ = std::fs::remove_dir_all(&root);
    }
}
