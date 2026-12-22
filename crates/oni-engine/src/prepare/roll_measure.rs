//! A roll's measure, the same in every shell: each frame read on the roll's film, window and mask, a negative's roll
//! combined and every frame written on it, a slide's windows laid from its roll's black; Auto White Point laid on both.

use super::*;
use oni_core::auto::Modes;
use oni_core::store::roll::WrittenFrame;
use oni_measure::roll::Measured;
use oni_settings::blocks::Gains;
use oni_settings::frame::{RollReference, Whites};
use slides::SlideRoll;

/// What a roll is measured on: its frames, film, window, flat-field mask and stock, the modes Settings sets, and the
/// open photo's live settings, read in place of its sidecar.
pub struct Asked {
    pub frames: Vec<String>,
    pub film: ConversionMode,
    pub window: Rect,
    pub mask: Option<FlatField>,
    pub stock: Option<String>,
    pub modes: Modes,
    pub open: Option<(String, PipelineSettings)>,
    /// Where a negative roll's whites stand, on its film's spans or on its own lights.
    pub whites: Whites,
    /// The reference the roll already stands on, which the measure reads on its decode and gives its lights: the base
    /// picked and the frames' own edits stay. None measures the roll afresh.
    pub on: Option<RollReference>,
}

/// A frame read: its tile, uncropped, where one was drawn, and the roll so far.
pub struct Landed<'a> {
    pub path: &'a str,
    pub tile: Option<&'a oni_measure::tiles::Picture>,
    pub roll: SoFar<'a>,
}

/// A roll as its frames land: a negative's frames that voted, and whether this one did; a slide roll's readings summed,
/// and whether this slide was read.
pub enum SoFar<'a> {
    Frames(&'a [Measured], bool),
    Slides(&'a SlideRoll, bool),
}

/// What a measure ends on: every frame written on the roll, none when stopped or when no frame voted, and the frames
/// read that held nothing to place an end on.
pub struct Ended {
    pub written: Option<Vec<WrittenFrame>>,
    pub blank: Vec<String>,
    pub stopped: bool,
}

/// The roll measured off the interface thread until `stop`, each frame told to `reading` as its read begins and to
/// `landed` as it is read, the modes' readings counted to `laying`, done of total; a digital roll is no measure.
pub fn measure(asked: Asked, stop: &AtomicBool, reading: &dyn Fn(&str), landed: impl FnMut(Landed), laying: &(dyn Fn(usize, usize) + Sync)) -> Ended {
    measure_until(asked, stop, &AtomicBool::new(false), reading, landed, laying)
}

/// `measure`, which also ends its reading at the next frame once `enough` is set: the roll is then combined from the
/// frames read so far and written on every frame, those never read included.
pub fn measure_until(
    asked: Asked,
    stop: &AtomicBool,
    enough: &AtomicBool,
    reading: &dyn Fn(&str),
    landed: impl FnMut(Landed),
    laying: &(dyn Fn(usize, usize) + Sync),
) -> Ended {
    match asked.film {
        ConversionMode::Positive => slides(asked, stop, enough, reading, landed, laying),
        _ => negatives(asked, stop, enough, reading, landed, laying),
    }
}

/// A colour negative roll laid with no frame read, on its stock's sheet or the generic film: every writable frame on the
/// camera's matrix, its black waiting on the base's pick and its white that film's span above; `asked`'s window not read.
pub fn generic(asked: Asked) -> Ended {
    let Asked { frames: paths, film, window, mask, stock, open, .. } = asked;
    let unwritten = Ended { written: None, blank: Vec::new(), stopped: false };
    let Some(reference) = oni_measure::roll::generic(stock.as_deref(), film) else { return unwritten };
    let stops = stops_of(&paths);
    let written = paths
        .iter()
        .filter_map(|path| {
            let (before, writable) = match &open {
                Some((p, live)) if p == path => (live.clone(), true),
                _ => sidecar::read(Path::new(path), mosaic(path)).map(|l| (l.settings, l.writable)).ok()?,
            };
            let mut start = measuring_start(&before, film, window, mask.as_ref(), stops(path), stock.as_deref());
            // No window was drawn for it: one written here would have its later readings take the holder for its lights.
            start.geometry.measure_window = before.geometry.measure_window;
            writable.then(|| (path.clone(), before, oni_core::balance::written(&reference, &start)))
        })
        .collect();
    Ended { written: Some(written), blank: Vec::new(), stopped: false }
}

/// Each frame's exposure in stops off the roll's common one, where both are read.
fn stops_of(paths: &[String]) -> impl Fn(&str) -> f32 {
    let common = CaptureExposure::common(&paths.iter().map(|p| CaptureExposure::read(Path::new(p))).collect::<Vec<_>>());
    move |path: &str| match (common, CaptureExposure::read(Path::new(path))) {
        (Some(c), Some(own)) => own.stops() - c.stops(),
        _ => 0.0,
    }
}

fn negatives(asked: Asked, stop: &AtomicBool, enough: &AtomicBool, reading: &dyn Fn(&str), mut landed: impl FnMut(Landed), laying: &(dyn Fn(usize, usize) + Sync)) -> Ended {
    let Asked { frames: paths, film, window, mask, stock, modes, open, whites, on } = asked;
    let stops = stops_of(&paths);
    let m = crate::measuring::measurer();
    // RGB passes: each band's magnification read once on the first frames, then each frame's shifts on its own preview.
    let triplets: Vec<(String, RgbPasses)> = paths.iter().filter_map(|p| rgb_passes::named_by(p).map(|r| (p.clone(), r))).collect();
    let registrar = crate::passes::Registrar::new(&triplets);
    let mut jobs: Vec<roll::Job> = Vec::new();
    let mut frames = Vec::new();
    let side = oni_measure::tiles::roll_tile();
    let mut blank = Vec::new();
    let mut readings = autos::Readings::new();
    // What a frame is measured from: its sidecar, whether the measure may write it, and its start on the roll's film,
    // window, mask and passes.
    let measured_from = |path: &str| {
        let (before, writable) = match &open {
            Some((p, live)) if p == path => (live.clone(), true),
            _ => sidecar::read(Path::new(path), mosaic(path)).map(|l| (l.settings, l.writable)).unwrap_or_default(),
        };
        let mut start = measuring_start(&before, film, window, mask.as_ref(), stops(path), stock.as_deref());
        if let Some(on) = on.as_ref().filter(|on| on.generic) {
            start.camera_channels = on.camera_channels;
        }
        if let Some(passes) = rgb_passes::named_by(path) {
            let passes = registrar.registered(path, passes);
            rgb_passes::hold_one(path, passes.clone());
            start.rgb_passes = Some(passes);
        }
        (before, writable, start)
    };
    let mut unread = paths.len();
    for (i, path) in paths.iter().enumerate() {
        if stop.load(Ordering::Relaxed) || enough.load(Ordering::Relaxed) {
            unread = i;
            break;
        }
        reading(path);
        let (before, writable, start) = measured_from(path);
        if !writable {
            continue;
        }
        let job = roll::Job { path: path.clone(), before, start };
        // Every frame of the measure draws its tile on the measuring copy, uncropped.
        let start = uncropped(&job.start);
        let voted = frames.len();
        let mut tile = None;
        if let Some((frame, drawn, kept)) = m.and_then(|m| {
            m.with(path, &start, |r, copy| {
                // Auto White Point's reading made now on the copy in hand, the frame's own framing, for the roll's end.
                let kept = modes.white.then(|| oni_measure::lighting_kept::kept(r, copy, &job.start)).flatten();
                Some((key::roll_measured(r, copy, path, &start), oni_measure::tiles::tile(r, copy, &start, side), kept))
            })
        }) {
            if let Some(kept) = kept {
                readings.insert(path.clone(), kept);
            }
            // A frame holding nothing to place an end on, a blank one, rides on the roll without a vote.
            match frame {
                Some(frame) => frames.push(frame),
                None => blank.push(path.clone()),
            }
            jobs.push(job);
            tile = drawn;
        }
        landed(Landed { path, tile: tile.as_ref(), roll: SoFar::Frames(&frames, frames.len() > voted) });
    }
    // Enough read: the frames never reached ride on the roll its readers combined, as a blank frame does.
    for path in &paths[unread..] {
        let (before, writable, start) = measured_from(path);
        if writable && !stop.load(Ordering::Relaxed) {
            jobs.push(roll::Job { path: path.clone(), before, start });
        }
    }
    let stopped = stop.load(Ordering::Relaxed);
    // The bare film is picked in the editor, on the roll measured: until then its colour waits on it.
    let channels = jobs.first().is_some_and(|j| j.start.camera_channels);
    let read = if stopped { None } else { roll::combined(&frames, film, None) };
    let reference = read.map(|read| match &on {
        Some(on) => roll::measured_on(on, &read, whites, film),
        None => {
            let fresh = RollReference { whites, awaiting_base: true, camera_channels: channels, ..read };
            roll::filmed(fresh.clone(), stock.as_deref(), film).unwrap_or(fresh)
        }
    });
    // A frame already on the roll keeps its edits; one that joins it starts from the roll's own rest.
    let laid = |job: &roll::Job, reference: &RollReference| {
        let stands = on.as_ref().is_some_and(|on| job.before.roll_reference.as_ref().is_some_and(|r| r.id == on.id));
        if !stands {
            return oni_core::balance::written(reference, &job.start);
        }
        let mut out = oni_core::balance::carried(reference, &job.before);
        out.geometry.measure_window = Some(window);
        out.flat_field = job.start.flat_field.clone();
        out
    };
    let mut written: Option<Vec<WrittenFrame>> = reference.map(|reference| jobs.iter().map(|j| (j.path.clone(), j.before.clone(), laid(j, &reference))).collect());
    // The white stands on the window's white, there without the base; the balance waits on the base's pick. A roll that
    // keeps its edits keeps its photos' whites with them.
    if let Some(written) = written.as_mut().filter(|_| on.is_none()) {
        autos::laid_with(written, Modes { balance: None, ..modes }, &readings, stop, laying);
    }
    let stopped = stop.load(Ordering::Relaxed);
    Ended { written: written.filter(|_| !stopped), blank, stopped }
}

/// A slide roll: every slide on the window, its gains at rest on the decode's white, its windows from the roll's black,
/// the densest its scan still resolves, to the backlight; never a roll reference.
fn slides(asked: Asked, stop: &AtomicBool, enough: &AtomicBool, reading: &dyn Fn(&str), mut landed: impl FnMut(Landed), laying: &(dyn Fn(usize, usize) + Sync)) -> Ended {
    let Asked { frames: paths, window, mask, modes, open, .. } = asked;
    let stops = stops_of(&paths);
    let m = crate::measuring::measurer();
    let film = ConversionMode::Positive;
    let side = oni_measure::tiles::roll_tile();
    let mut written: Vec<WrittenFrame> = Vec::new();
    let mut blank = Vec::new();
    let mut roll = SlideRoll::default();
    let mut readings = autos::Readings::new();
    let before_of = |path: &str| match &open {
        Some((p, live)) if p == path => Some(live.clone()),
        _ => sidecar::read(Path::new(path), mosaic(path)).ok().filter(|l| l.writable).map(|l| l.settings),
    };
    let mut unread = paths.len();
    for (i, path) in paths.iter().enumerate() {
        if stop.load(Ordering::Relaxed) || enough.load(Ordering::Relaxed) {
            unread = i;
            break;
        }
        reading(path);
        let before = before_of(path);
        let mut tile = None;
        let mut read_one = false;
        if let Some(before) = before {
            let start = roll::slide(&before, window, mask.as_ref(), stops(path));
            let seen = uncropped(&start);
            let read = m.and_then(|m| {
                m.with(path, &seen, |r, copy| {
                    let kept = modes.white.then(|| oni_measure::lighting_kept::kept(r, copy, &start)).flatten();
                    Some((key::slide_read(r, copy, &seen), oni_measure::tiles::tile(r, copy, &seen, side), kept))
                })
            });
            if let Some((read, drawn, kept)) = read {
                if let Some(kept) = kept {
                    readings.insert(path.clone(), kept);
                }
                tile = drawn;
                match read {
                    Some(read) => {
                        roll.add(&read.rgb);
                        read_one = true;
                    }
                    None => blank.push(path.clone()),
                }
                written.push((path.clone(), before, start));
            }
        }
        landed(Landed { path, tile: tile.as_ref(), roll: SoFar::Slides(&roll, read_one) });
    }
    // Enough read: the slides never reached are levelled on the roll's black as the others.
    for path in &paths[unread..] {
        if let Some(before) = before_of(path).filter(|_| !stop.load(Ordering::Relaxed)) {
            let start = roll::slide(&before, window, mask.as_ref(), stops(path));
            written.push((path.clone(), before, start));
        }
    }
    // The decode's white at rest, the base each Source Balance rests on; the windows from the roll's black to the
    // backlight there.
    for (_, _, s) in &mut written {
        let rest = oni_measure::auto_levels::resting(film, s.density_ceiling);
        let levels = rest.map(|w| oni_core::balance::Suggestion { black: roll.black().unwrap_or(w.black), ..w });
        *s = oni_core::balance::levelled(&oni_core::balance::Balance { stops: [Gains::BASE; 3], levels }, s);
        s.measured_gains = None;
    }
    if !stop.load(Ordering::Relaxed) {
        autos::laid_with(&mut written, modes, &readings, stop, laying);
    }
    let stopped = stop.load(Ordering::Relaxed);
    Ended { written: (!stopped).then_some(written), blank, stopped }
}

/// Whether the photo at `path` opens with no Prepare (`prepare::prepared`).
pub fn prepared(path: &str) -> bool {
    super::prepared(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three negatives of an orange mask over a gradient, as a scanner writes them, in a folder of their own.
    fn roll(name: &str) -> (std::path::PathBuf, Vec<String>) {
        let root = std::env::temp_dir().join(format!("oni-measure-until-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let frames = (0..3)
            .map(|i| {
                let path = root.join(format!("frame{i}.tif"));
                let picture = image::RgbImage::from_fn(240, 160, |x, y| {
                    let t = (x + y + 40 * i) as f32 / 440.0;
                    image::Rgb([(230.0 - 150.0 * t) as u8, (160.0 - 120.0 * t) as u8, (110.0 - 90.0 * t) as u8])
                });
                picture.save(&path).unwrap();
                path.to_string_lossy().into_owned()
            })
            .collect();
        (root, frames)
    }

    fn asked(frames: Vec<String>) -> Asked {
        Asked { frames, film: ConversionMode::Negative, window: Rect::UNIT, mask: None, stock: None, modes: Modes::OFF, open: None, whites: Whites::Extremes, on: None }
    }

    #[test]
    fn enough_read_writes_every_frame_on_the_frames_read() {
        if crate::measuring::measurer().is_none() {
            return println!("SKIPPED the measure: no device");
        }
        let (root, frames) = roll("enough");
        let (stop, enough) = (AtomicBool::new(false), AtomicBool::new(false));
        let mut read = 0;
        let ended = measure_until(asked(frames.clone()), &stop, &enough, &|_| {}, |landed| {
            read += 1;
            if matches!(landed.roll, SoFar::Frames(_, true)) {
                enough.store(true, Ordering::Relaxed);
            }
        }, &|_, _| {});
        let written = ended.written.expect("a roll from the frames read");
        assert_eq!(read, 1, "reading ends once a frame voted");
        assert_eq!(written.iter().map(|(p, _, _)| p.clone()).collect::<Vec<_>>(), frames, "every frame written");
        assert!(!ended.stopped);
        let reference = |i: usize| written[i].2.roll_reference.clone().expect("on the roll");
        assert_eq!(reference(2).id, reference(0).id, "a frame never read takes the roll's reference");
        // Twin: a stop at the same frame writes nothing.
        let ended = measure_until(asked(frames), &stop, &AtomicBool::new(false), &|_| {}, |_| stop.store(true, Ordering::Relaxed), &|_, _| {});
        assert!(ended.written.is_none() && ended.stopped);
        let _ = std::fs::remove_dir_all(&root);
    }
}
