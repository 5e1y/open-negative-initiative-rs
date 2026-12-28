//! The roll read ahead of the hand, so a photo opens, a key answers and a picture stands in at once.

use super::viewing::Viewing;
use oni_engine::prepare::window_found::Scanned;
use super::*;

/// A photo to read ahead, and the name its pictures are kept under.
pub(crate) struct Neighbour {
    pub path: String,
    pub key: String,
}

/// What to read ahead: the photo the hand stands on, none in the grid, then the others in the order it may reach them, and the
/// roll they were scanned on, which each one's window is found by.
#[derive(Default)]
pub(crate) struct Ahead {
    pub open: Option<Neighbour>,
    pub others: Vec<Neighbour>,
    pub scanned: Scanned,
}

/// The photos around the open one laid on the GPU too, the next then the one before, twice: a move to one only renders it.
const NEAR: usize = 4;

/// What the thread reading the roll ahead works with.
pub(super) struct Reader {
    pub viewing: Arc<Viewing>,
    pub waits: Arc<crate::pace::Waits>,
    pub stand_ins: StandIns,
    pub engine: Shared,
    pub negatives: Negatives,
}

impl Reader {
    /// The photos of each list made ready in order, each whole before the next, so the nearest answers first. Every step
    /// waits for the hand to rest and for an export's end, and a newer list replaces one under way.
    pub fn read_ahead(&self, ahead: &Arc<Latest<Ahead>>) {
        oni_engine::decode_gate::in_background();
        let newer = ahead.clone();
        oni_engine::decode_gate::only_while(move || !newer.waiting());
        while let Taken::Value(Ahead { open, others, scanned }) = ahead.take(None) {
            // A step of a list a newer one replaced is skipped; a photo that panics leaves those after it to be read.
            let step = |run: &dyn Fn()| {
                self.viewing.alone();
                if !ahead.waiting() {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
                }
            };
            // The measuring copy a pick of the film base and each automatic key read, made before their press.
            let copied = || {
                if let (Some(open), Some(m)) = (&open, oni_engine::measuring::measurer()) {
                    let s = opened(&open.path, crate::roll::kept(&open.path), &scanned);
                    step(&|| m.prepare(&open.path, &s));
                    if crate::roll::reference(&s).is_some() {
                        step(&|| m.prepare_base(&open.path, &crate::roll::start(&s)));
                    }
                }
            };
            let others = within(&others, crate::DECODES_KEPT);
            copied();
            let photos: Vec<&Neighbour> = open.iter().chain(others).collect();
            let mut found = false;
            let near = if open.is_some() { NEAR + 1 } else { 0 };
            for (i, photo) in photos.iter().enumerate() {
                if ahead.waiting() {
                    break;
                }
                let (path, s) = (&photo.path, crate::roll::kept(&photo.path));
                let reading = Reading::of(&s);
                step(&|| self.decoded(path, &reading, photos.get(i + 1).map(|next| next.path.as_str()), ahead));
                if !oni_engine::prepare::prepared(path) {
                    continue;
                }
                let own = std::cell::OnceCell::new();
                step(&|| {
                    let _ = own.set(crate::roll::own::settled(path, s.clone(), &scanned));
                });
                let mut s = own.into_inner().unwrap_or(s);
                // Every picture of the roll found before one is read: together they say where each one's window stands.
                if !found && s.geometry.measure_window.is_none() && crate::roll::reference(&s).is_some() {
                    scanned.photos.iter().for_each(|p| step(&|| scanned.ahead(p)));
                    found = true;
                }
                s = opened(path, s, &scanned);
                // What the photo gives its roll, so the roll's measure reads none, its tile drawn long before or not.
                if crate::roll::reference(&s).is_some() {
                    step(&|| {
                        let _ = crate::roll::lights::of(path, &s);
                    });
                }
                if i < near {
                    step(&|| {
                        let _ = self.negatives.of(&self.engine, path, reading.clone());
                    });
                }
                step(&|| {
                    let _ = oni_engine::measuring::measured(path, &s);
                });
                step(&|| {
                    let _ = oni_engine::measuring::white::read(path, &s, false);
                });
                // Asked again after each, so the open photo's copy is never the one let go.
                copied();
                step(&|| self.stand_ins.draw(path, &photo.key, &scanned));
            }
        }
    }

    /// `path` decoded into the disk cache, the file of the photo `after` it read from its card meanwhile: a card takes as
    /// long to give a file as the phone to decode one, so the two run together.
    fn decoded(&self, path: &str, reading: &Reading, after: Option<&str>, ahead: &Latest<Ahead>) {
        if render::is_kept(Path::new(path), reading) {
            return;
        }
        let began = Instant::now();
        std::thread::scope(|scope| {
            if let Some(next) = after.filter(|p| !render::is_kept(Path::new(p), &Reading::of(&crate::roll::kept(p)))) {
                scope.spawn(|| {
                    let began = Instant::now();
                    if through(Path::new(next), || !ahead.waiting()) {
                        self.waits.took(crate::pace::Wait::File, began.elapsed());
                    }
                });
            }
            render::keep(Path::new(path), reading);
            self.waits.took(crate::pace::Wait::Ahead, began.elapsed());
        });
    }
}

/// `s` as the photo at `path` opens on it: in the window its picture is found in where a film's was never laid.
fn opened(path: &str, mut s: PipelineSettings, scanned: &Scanned) -> PipelineSettings {
    if let Some(window) = crate::window::missing(path, &s, scanned) {
        s.geometry.measure_window = Some(window);
    }
    s
}

/// The file at `path` read to its end, which leaves it in the system's memory, while `wanted` holds; whether it was.
fn through(path: &Path, wanted: impl Fn() -> bool) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else { return false };
    let mut block = vec![0u8; 1 << 20];
    while wanted() {
        match std::io::Read::read(&mut file, &mut block) {
            Ok(0) => return true,
            Ok(_) => {}
            Err(_) => return false,
        }
    }
    false
}

/// The first of `photos` whose decodes the disk cache holds together in `most` bytes: past them, each would push out one
/// just made.
fn within(photos: &[Neighbour], most: u64) -> &[Neighbour] {
    let mut held = 0;
    let fits = |p: &Neighbour| {
        // Half the sensor's sides, three 16-bit samples a pixel; a file whose head is unread costs nothing here.
        held += oni_decode::full_size(Path::new(&p.path)).map_or(0, |(w, h)| (w as u64 / 2) * (h as u64 / 2) * 6);
        held <= most
    };
    &photos[..photos.iter().map(fits).take_while(|f| *f).count()]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A photo opened, those the hand has not reached stand ready behind it: read by the automatic modes and drawn.
    #[test]
    fn a_photo_open_makes_the_others_ready() {
        let Some((root, core)) = crate::roll::tests::prepared("ready") else { return crate::skipped("SKIPPED the roll read ahead: no device") };
        core.ask_photo(0);
        core.open_photo(0).expect("a prepared photo");
        let until = Instant::now() + Duration::from_secs(60);
        while core.stand_in(2).is_none() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(core.stand_in(1).is_some() && core.stand_in(2).is_some(), "both drawn ahead");
        let path = core.path_of(2).expect("a photo");
        assert!(oni_engine::measuring::kept(&path, &crate::roll::kept(&path)).is_some(), "its balance read ahead");
        let laid = |i: u32| core.path_of(i).is_some_and(|p| core.negatives.0.lock().expect("negatives").iter().any(|(at, _, slot)| *at == p && slot.get().is_some()));
        assert!(laid(1) && laid(2), "both on the GPU, so a move to one only renders it");
        // Twin: a photo past the roll's end never stands ready.
        assert!(core.stand_in(3).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_is_read_to_its_end_only_while_it_is_wanted() {
        let at = std::env::temp_dir().join(format!("oni-through-{}", std::process::id()));
        std::fs::write(&at, vec![7u8; 3 << 20]).expect("a file");
        assert!(through(&at, || true));
        let left = std::cell::Cell::new(2);
        assert!(!through(&at, || left.replace(left.get() - 1) > 0), "twin: called off after two blocks");
        let _ = std::fs::remove_file(&at);
        assert!(!through(&at, || true), "a file gone is not read");
    }

    /// A step ahead waits for the hand's last frame, then for its rest; the twin finds nobody at work and goes on at once.
    #[test]
    fn a_step_ahead_waits_for_the_hand_to_rest() {
        let viewing = Viewing::default();
        let took = |v: &Viewing| {
            let began = Instant::now();
            v.rested();
            began.elapsed()
        };
        assert!(took(&viewing) < Duration::from_millis(100));
        viewing.moved(|| ());
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(400));
                viewing.painted(|| false);
            });
            assert!(took(&viewing) >= Duration::from_millis(390), "past its rest, a frame still painting holds it");
        });
        viewing.moved(|| ());
        viewing.painted(|| false);
        assert!(took(&viewing) >= Duration::from_millis(250), "a frame just painted is a hand still moving");
    }

    #[test]
    fn a_step_ahead_waits_for_the_export_chosen_and_written() {
        let viewing = Viewing::default();
        viewing.holds(Hold::Chosen, true);
        viewing.holds(Hold::Written, true);
        std::thread::scope(|s| {
            let step = s.spawn(|| viewing.alone());
            viewing.holds(Hold::Chosen, false);
            std::thread::sleep(Duration::from_millis(100));
            assert!(!step.is_finished(), "one still written holds it");
            // Twin: a hand at rest alone would have let it go on.
            viewing.rested();
            viewing.holds(Hold::Away, true);
            viewing.holds(Hold::Written, false);
            std::thread::sleep(Duration::from_millis(100));
            assert!(!step.is_finished(), "away from the screen, nothing is read ahead");
            viewing.holds(Hold::Away, false);
        });
    }

    /// A tile waits for the frame under the hand, never for the photo a roll opens under its grid; an export waits for both.
    #[test]
    fn a_tile_waits_for_a_frame_and_never_for_an_opening() {
        let viewing = Viewing::default();
        let most = Duration::from_millis(200);
        let took = |wait: &dyn Fn()| {
            let began = Instant::now();
            wait();
            began.elapsed()
        };
        let opening = viewing.opening();
        assert!(took(&|| viewing.stilled(most)) < most / 2);
        // Twin: waiting on all the viewer's work, each tile of the grid would hold its bound until that photo is open.
        assert!(took(&|| viewing.yielded(most)) >= most);
        viewing.moved(|| ());
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(most / 4);
                viewing.painted(|| false);
            });
            let waited = took(&|| viewing.stilled(4 * most));
            assert!(waited >= most / 5 && waited < 2 * most, "freed as the frame lands, a photo still opening: {waited:?}");
        });
        drop(opening);
    }

    #[test]
    fn the_photos_read_ahead_are_those_the_cache_holds_together() {
        let dir = std::env::temp_dir().join(format!("oni-within-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let photos: Vec<Neighbour> = (0..4)
            .map(|i| {
                let path = dir.join(format!("{i}.dng"));
                oni_fixtures::dng::mosaic_dng(&path);
                Neighbour { path: path.to_string_lossy().into_owned(), key: String::new() }
            })
            .collect();
        // A 96 by 64 mosaic decodes to 48 by 32 pixels of six bytes.
        let one = 48 * 32 * 6;
        assert_eq!(within(&photos, 2 * one).len(), 2);
        assert_eq!(within(&photos, 2 * one - 1).len(), 1);
        // Twin: a cache with room for all takes the whole roll.
        assert_eq!(within(&photos, 4 * one).len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
