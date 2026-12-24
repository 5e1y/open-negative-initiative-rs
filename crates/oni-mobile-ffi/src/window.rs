//! The measuring window: where a photo's lights and its automatic keys are read, found on its scan as it opens, shown and
//! moved over the photo in the editor, and proposed for a whole roll before its measure.

use crate::roll::{Photo, Reader, Window, filmed, kept, reference};
use crate::{Core, Done, State, failed};
use oni_core::command::Command;
use oni_engine::prepare::window_found;
use oni_i18n::tr;
use oni_settings::PipelineSettings;
use oni_settings::cg::Rect;
use oni_settings::frame::RollReference;
use oni_settings::geometry::{absolute, relative};
use std::path::Path;
use std::sync::MutexGuard;

/// `s`'s measuring window on the photo as shown, cut to it; none on a photo no film holds.
pub(crate) fn shown(s: &PipelineSettings) -> Option<Window> {
    reference(s)?;
    let seen = relative(s.geometry.measure_window?, s.geometry.crop);
    let (left, low) = (seen.x.max(0.0), seen.y.max(0.0));
    let (right, high) = ((seen.x + seen.width).min(1.0), (seen.y + seen.height).min(1.0));
    Some(of(Rect { x: left, y: low, width: right - left, height: high - low }))
}

/// The window found for the photo at `path` where it holds a film and was never given one.
pub(crate) fn missing(path: &str, s: &PipelineSettings) -> Option<Rect> {
    reference(s).filter(|_| s.geometry.measure_window.is_none()).map(|_| window_found::window_of(Path::new(path), &s.geometry))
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
    /// The window the open roll's pictures hold, proposed before its measure, read off its photos' previews; none where no
    /// film's edge shows. The flat-field is left out.
    pub fn found_window(&self) -> Option<Window> {
        let photos: Vec<_> = {
            let st = self.lock();
            let flat = self.flat_field(&st);
            st.photos.iter().enumerate().filter(|(i, _)| Some(*i) != flat).map(|(_, p)| p.clone()).collect()
        };
        let turned: Vec<_> = photos.into_iter().map(|p| (kept(&p).geometry, p)).map(|(g, p)| (p, g)).collect();
        window_found::window_over(&turned).map(of)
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
        s.geometry.measure_window = missing(&path, &s);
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
                to = st.lit(to, &s)?;
            } else if r.lights.is_some() {
                // A measured roll's lights are its photos' own: the photo moved, they are combined again.
                let (again, read, _) = self.roll_read(st, &s, &r, r.spreads.is_some(), (|_| (), || ()), || true)?;
                st = again;
                if st.path()? != path {
                    return st.photo();
                }
                to = oni_measure::roll::measured_on(&RollReference { spreads: read.spreads, ..to }, &read, r.whites, s.mode);
            }
            let to = oni_measure::span::placed(crate::roll::own::read(path, &s, to));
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
        assert!(edges.iter().all(|e| (26.0..42.0).contains(e)), "just inside the picture: {edges:?}");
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
        assert!(held.x * 600.0 > 26.0 && held.width > 0.8, "{held:?}");
        assert!(cropped.is_none_or(|w| w.x < held.x), "{cropped:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
