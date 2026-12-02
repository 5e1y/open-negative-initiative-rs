use super::*;
use oni_decode::{Branch, container, route};

const W: usize = 5;
const H: usize = 3;
const STRIDE: usize = 7;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oni-coolscan-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn plane(channel: usize) -> Vec<u16> {
    (0..STRIDE * H).map(|i| (1000 + channel * 20000 + i * 311) as u16).collect()
}

/// The furthest any channel of the decode lies from the planes read at `stride`.
fn worst(pixels: &[[f32; 4]], planes: &[Vec<u16>; 3], stride: usize) -> f32 {
    let mut worst = 0.0f32;
    for y in 0..H {
        for x in 0..W {
            for c in 0..3 {
                let meant = f32::from(planes[c][y * stride + x]) / 65535.0;
                worst = worst.max((pixels[y * W + x][c] - meant).abs());
            }
        }
    }
    worst
}

#[test]
fn the_decode_reads_a_scan_as_the_scanner_gave_it() {
    let dir = folder("decode");
    let path = dir.join("scan.tif");
    let planes = [plane(0), plane(1), plane(2)];
    let frame = Frame { planes: [&planes[0], &planes[1], &planes[2]], width: W, height: H, stride: STRIDE, dpi: 4000 };
    write(&path, &frame, &kept()).unwrap();

    assert_eq!(route(&path), Branch::LinearRgb);
    let read = container::linear(&path, None).unwrap();
    assert_eq!((read.width, read.height), (W, H));
    assert!(worst(&read.pixels, &planes, STRIDE) < 1e-6);
    // Twins: the padding read as film, and two channels swapped.
    assert!(worst(&read.pixels, &planes, W) > 1e-3);
    let [r, g, b] = planes;
    assert!(worst(&read.pixels, &[b, g, r], STRIDE) > 1e-3);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn kept() -> Shot {
    let exposure = Exposure { red: Some(59069), green: Some(36206), blue: Some(31287), infrared: None };
    Shot { scanner: "LS-40 ED".into(), film: Film::BlackAndWhite, metered: Metered::Together, exposure }
}

fn job(folder: &Path) -> Job {
    Job {
        scanner: 0,
        film: Film::BlackAndWhite,
        metered: Metered::Together,
        area: crate::Area::default(),
        remove_dust: true,
        dpi: None,
        readings: 1,
        format: None,
        folder: folder.to_path_buf(),
        name: "Roll".into(),
    }
}

#[test]
fn a_rolls_next_strip_takes_its_exposure_off_its_scans_on_the_same_scanner_and_film() {
    let dir = folder("shots");
    let plane = plane(0);
    let frame = Frame { planes: [&plane, &plane, &plane], width: W, height: H, stride: STRIDE, dpi: 2900 };
    let job = job(&dir);
    // A file of another program's, and a scan saved before any kept its exposure, say nothing.
    std::fs::write(dir.join("A.tif"), b"II*\0no scan").unwrap();
    let earlier = |job: &Job, scanner: &str| super::earlier(job, scanner).unwrap();
    assert_eq!((first_shot(&dir), earlier(&job, "LS-40 ED")), (None, None));
    write(&dir.join("Roll 01.tif"), &frame, &kept()).unwrap();
    assert_eq!(shot(&dir.join("Roll 01.tif")), Some(kept()));
    assert_eq!(earlier(&job, "LS-40 ED"), Some(kept().exposure));
    // Twins: another scanner, whose units are its own, another film, colours exposed apart, and an empty folder are each
    // metered anew.
    assert_eq!(earlier(&job, "LS-50 ED"), None);
    assert_eq!(earlier(&Job { film: Film::ColourNegative, ..job.clone() }, "LS-40 ED"), None);
    assert_eq!(earlier(&Job { metered: Metered::Separately, ..job.clone() }, "LS-40 ED"), None);
    let colour = Shot { film: Film::ColourNegative, ..kept() };
    write(&dir.join("Roll 02.tif"), &frame, &colour).unwrap();
    // A colour film whose infrared was never read keeps its colours, its infrared read now; one read since is taken whole.
    assert_eq!(colour.exposure.infrared, None);
    assert_eq!(earlier(&Job { film: Film::ColourNegative, ..job.clone() }, "LS-40 ED"), Some(colour.exposure));
    assert_eq!(earlier(&Job { film: Film::ColourNegative, remove_dust: false, ..job.clone() }, "LS-40 ED"), Some(colour.exposure));
    let cleaned = Shot { exposure: Exposure { infrared: Some(70), ..colour.exposure }, ..colour.clone() };
    write(&dir.join("Roll 03.tif"), &frame, &cleaned).unwrap();
    assert_eq!(earlier(&Job { film: Film::ColourNegative, ..job.clone() }, "LS-40 ED"), Some(cleaned.exposure));
    assert_eq!(earlier(&Job { folder: dir.join("none"), ..job.clone() }, "LS-40 ED"), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_strip_is_numbered_after_the_highest_scan_and_fills_no_gap() {
    let dir = folder("next");
    assert_eq!(next(&dir, "Roll"), 1);
    for name in ["Roll 01.tif", "Roll 06.tif", "Roll 09.tif.json", "Roll 2 40.tif", "Rolls 50.tif"] {
        std::fs::write(dir.join(name), b"kept").unwrap();
    }
    assert_eq!(next(&dir, "Roll"), 7);
    // Twin: the first name free is the place of a scan taken out.
    assert_eq!(free(&dir, "Roll", 1).1, 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_scan_takes_the_next_free_name() {
    let dir = folder("names");
    assert_eq!(free(&dir, "Roll", 1), (dir.join("Roll 01.tif"), 1));
    std::fs::write(dir.join("Roll 01.tif"), b"kept").unwrap();
    std::fs::write(dir.join("Roll 02.tif"), b"kept").unwrap();
    assert_eq!(free(&dir, "Roll", 1), (dir.join("Roll 03.tif"), 3));
    // Twin: once the first is taken out, its name is free again.
    std::fs::remove_file(dir.join("Roll 01.tif")).unwrap();
    assert_eq!(free(&dir, "Roll", 1), (dir.join("Roll 01.tif"), 1));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_scan_the_cloud_keeps_away_is_never_opened_and_stops_a_strip_only_it_could_expose() {
    let dir = folder("away");
    let plane = plane(0);
    let frame = Frame { planes: [&plane, &plane, &plane], width: W, height: H, stride: STRIDE, dpi: 2900 };
    let first = dir.join("Roll 01.tif");
    write(&first, &frame, &kept()).unwrap();
    let away: Away = &|path, _| path.ends_with("Roll 01.tif");
    assert_eq!(scans(&dir, away), (vec![], true));
    assert!(matches!(earlier_among(&job(&dir), "LS-40 ED", away), Err(Error::Away)));
    // Colours exposed apart are metered on every strip: nothing in the cloud holds them up.
    assert!(matches!(earlier_among(&Job { metered: Metered::Separately, ..job(&dir) }, "LS-40 ED", away), Ok(None)));
    // A scan on the disk that another film exposed is no answer; one that matches is, the first left where it is.
    write(&dir.join("Roll 02.tif"), &frame, &Shot { film: Film::ColourNegative, ..kept() }).unwrap();
    assert!(matches!(earlier_among(&job(&dir), "LS-40 ED", away), Err(Error::Away)));
    let exposure = Exposure { red: Some(1), ..kept().exposure };
    write(&dir.join("Roll 03.tif"), &frame, &Shot { exposure, ..kept() }).unwrap();
    assert_eq!(earlier_among(&job(&dir), "LS-40 ED", away).unwrap(), Some(exposure));
    // Twin: on the disk, the first is read, and is the one taken.
    assert_eq!(earlier(&job(&dir), "LS-40 ED").unwrap(), Some(kept().exposure));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Opened, a pipe nothing writes to waits for good: the listing is checked before anything reads it.
#[cfg(unix)]
#[test]
fn a_pipe_named_as_a_scan_is_never_opened() {
    let dir = folder("pipe");
    let pipe = dir.join("Roll 01.tif");
    assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    assert_eq!(scans(&dir, &|_, _| true), (vec![], false));
    assert!(first_shot(&dir).is_none() && matches!(earlier(&job(&dir), "LS-40 ED"), Ok(None)));
    // Twin: a file of that name is listed.
    std::fs::remove_file(&pipe).unwrap();
    std::fs::write(&pipe, b"kept").unwrap();
    assert_eq!(scans(&dir, &|_, _| false), (vec![pipe], false));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_roll_spelled_otherwise_than_its_scans_is_numbered_after_them() {
    let dir = folder("spelled");
    // An accent in two characters, and a capital whose small letter is longer than it.
    let names = ["ROLL 06.TIF", "E\u{301}te\u{301} 04.tif", "\u{130}zmir 08.tif"];
    for name in names {
        std::fs::write(dir.join(name), b"kept").unwrap();
    }
    for (roll, after) in [("Roll", 7), ("\u{e9}t\u{e9}", 5), ("\u{130}ZMIR", 9)] {
        assert_eq!(next(&dir, roll), after, "{roll}");
        // Twin: compared as they are spelled, no scan is this roll's.
        assert!(names.iter().all(|n| !n.starts_with(roll)), "{roll}");
    }
    // Twin: a name that differs by more than its spelling is another roll's.
    assert_eq!((next(&dir, "Rol"), next(&dir, "ete")), (1, 1));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_scan_never_replaces_one_that_takes_its_name_as_it_lands() {
    let dir = folder("race");
    let plane = plane(0);
    let frame = Frame { planes: [&plane, &plane, &plane], width: W, height: H, stride: STRIDE, dpi: 2900 };
    let first = dir.join("Roll 01.tif");
    // Another ONI's scan takes the name once it was found free.
    let raced = |rename: &dyn Fn(&Path, &Path) -> io::Result<()>| {
        let _ = std::fs::remove_file(&first);
        let staged = staging(&dir);
        write(&staged, &frame, &kept()).unwrap();
        landed(&staged, &dir, "Roll", 1, &|from, to| {
            if !first.exists() {
                std::fs::write(&first, b"another's").unwrap();
            }
            rename(from, to)
        })
    };
    assert_eq!(raced(&rename_new).unwrap(), (dir.join("Roll 02.tif"), 2));
    assert_eq!(std::fs::read(&first).unwrap(), b"another's");
    assert_eq!(shot(&dir.join("Roll 02.tif")), Some(kept()));
    // Twin: the rename that replaces loses the other's scan.
    assert_eq!(raced(&|from, to| std::fs::rename(from, to)).unwrap(), (first.clone(), 1));
    assert_eq!(shot(&first), Some(kept()));

    // Saved through `add`, the next scan takes the next name and leaves nothing else behind.
    assert_eq!(add(&dir, "Roll", 1, &frame, &kept()).unwrap(), (dir.join("Roll 03.tif"), 3));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
    // Any other refusal is returned at once, never tried under another name.
    let tries = std::cell::Cell::new(0);
    let refused = landed(&first, &dir, "Roll", 1, &|_, _| {
        tries.set(tries.get() + 1);
        Err(io::ErrorKind::PermissionDenied.into())
    });
    assert_eq!((refused.unwrap_err().kind(), tries.get()), (io::ErrorKind::PermissionDenied, 1));
    // Twin: two saves at once never stage under one name.
    assert_ne!(staging(&dir), staging(&dir));
    std::fs::remove_dir_all(&dir).unwrap();
}
