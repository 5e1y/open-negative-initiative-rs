//! The roll read ahead of the hand, so a photo opens, a key answers and a picture stands in at once.

use super::screens::Viewing;
use super::*;

/// A photo to read ahead, and the name its pictures are kept under.
pub(crate) struct Neighbour {
    pub path: String,
    pub key: String,
}

/// What to read ahead: the photo the hand stands on, none in the grid, then the others in the order it may reach them.
#[derive(Default)]
pub(crate) struct Ahead {
    pub open: Option<Neighbour>,
    pub others: Vec<Neighbour>,
}

/// The photos of each list made ready in order, each whole before the next, so the nearest answers first. Every step waits
/// behind the hand's own work, and a newer list replaces one under way.
pub(super) fn read_ahead(ahead: &Arc<Latest<Ahead>>, viewing: &Viewing, waits: &crate::pace::Waits, stand_ins: &StandIns) {
    oni_engine::decode_gate::in_background();
    let newer = ahead.clone();
    oni_engine::decode_gate::only_while(move || !newer.waiting());
    while let Taken::Value(Ahead { open, others }) = ahead.take(None) {
        // A step of a list a newer one replaced is skipped; a photo that panics leaves those after it to be read.
        let step = |run: &dyn Fn()| {
            viewing.yielded(AHEAD_YIELD);
            if !ahead.waiting() {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
            }
        };
        // The measuring copy a pick of the film base and each automatic key read, made before their press.
        let copied = || {
            if let (Some(open), Some(m)) = (&open, oni_engine::measuring::measurer()) {
                step(&|| m.prepare(&open.path, &crate::roll::kept(&open.path)));
            }
        };
        let others = within(&others, crate::DECODES_KEPT);
        copied();
        for photo in open.iter().chain(others) {
            if ahead.waiting() {
                break;
            }
            let (path, s) = (&photo.path, crate::roll::kept(&photo.path));
            let began = Instant::now();
            step(&|| render::keep(Path::new(path), &Reading::of(&s)));
            waits.took(crate::pace::Wait::Ahead, began.elapsed());
            if oni_engine::prepare::prepared(path) {
                step(&|| {
                    let _ = oni_engine::measuring::measured(path, &s);
                });
                step(&|| {
                    let _ = oni_engine::measuring::white::read(path, &s, false);
                });
                // Asked again after each, so the open photo's copy is never the one let go.
                copied();
                step(&|| stand_ins.draw(path, &photo.key));
            }
        }
    }
}

/// The longest a decode ahead waits on the viewer's work, so a long gesture still lets the roll be read.
const AHEAD_YIELD: Duration = Duration::from_millis(500);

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
        // Twin: a photo past the roll's end never stands ready.
        assert!(core.stand_in(3).is_none());
        let _ = std::fs::remove_dir_all(&root);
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
