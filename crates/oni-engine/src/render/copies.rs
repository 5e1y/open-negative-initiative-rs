//! Reduced copies kept on disk: each photo's decode averaged down to the measure's side at its first decode, so a roll
//! measured, read together or drawn again reads 8 MB a photo and decodes no file.

use super::*;
use half::f16;
use half::slice::{HalfFloatSliceExt, HalfBitsSliceExt};
use std::io::{Read, Write};
use std::sync::RwLock;

/// A copy's long side: the measure's own, so a copy is read as it is.
pub const SIDE: f64 = oni_measure::reader::MEASURE_SIDE;

/// Where copies are kept and the bytes they may take; none keeps nothing, each asker decoding as it did.
static PLACE: RwLock<Option<(PathBuf, u64)>> = RwLock::new(None);

/// The format and the way a decode is reduced: a file of another is not read, and is written over.
const MAGIC: &[u8; 8] = b"ONICPY1\0";

/// Keeps copies in `dir`, the oldest let go past `cap` bytes.
pub fn keep_in(dir: PathBuf, cap: u64) {
    if let Ok(mut p) = PLACE.write() {
        *p = Some((dir, cap));
    }
}

/// The folder copies are kept in, where what was read on them is kept beside them.
pub(crate) fn folder() -> Option<PathBuf> {
    PLACE.read().ok()?.as_ref().map(|(dir, _)| dir.clone())
}

/// Whether copies are kept at all, which only the phone asks.
pub fn kept() -> bool {
    PLACE.read().is_ok_and(|p| p.is_some())
}

/// Whether the photo at `path` has its copy kept, so a use no longer than `SIDE` decodes nothing.
pub fn holds(path: &Path, reading: &Reading) -> bool {
    let key = oni_decode::cache::key(path, &format!("{reading:?}"));
    folder().zip(key).is_some_and(|(dir, key)| file(&dir, &key).exists())
}

/// The photo at `path` for a use no longer than `SIDE`: its copy, made and kept at its first decode; the preview's own
/// decode where no copy is kept, or for a frame of three passes, whose files are three.
pub fn of(path: &Path, reading: Reading) -> Result<Decoded, String> {
    kept_in(PLACE.read().ok().and_then(|p| p.clone()), path, reading)
}

/// `of` for copies kept in `place`, a folder and the bytes it may take.
fn kept_in(place: Option<(PathBuf, u64)>, path: &Path, reading: Reading) -> Result<Decoded, String> {
    let key = oni_decode::cache::key(path, &format!("{reading:?}"));
    let (Some((dir, cap)), Some(key), None) = (place, key, &reading.passes) else {
        return decode_for(path, reading, PREVIEW_SIDE);
    };
    // The same photo asked by two threads is decoded by the first, the other reading back what it kept.
    let _flight = oni_decode::cache::Flight::take(&key);
    if let Some(kept) = read(&dir, &key) {
        return Ok(kept);
    }
    Ok(made((&dir, cap), &key, &decode_for(path, reading, PREVIEW_SIDE)?))
}

/// The copy of `decoded`, kept in `dir` under `key`.
fn made((dir, cap): (&Path, u64), key: &str, decoded: &Decoded) -> Decoded {
    let mut linear = shrunk(&decoded.linear, SIDE);
    // Rounded as its file holds it, so the first reading and every later one read the same light.
    linear.pixels.iter_mut().flatten().for_each(|v| *v = f16::from_f32(*v).to_f32());
    let made = Decoded { linear, ..*decoded };
    // A copy the disk refuses is made again at the next ask.
    if store(dir, key, &made).is_ok() {
        oni_decode::cache::trim(dir, KIND, cap);
    }
    made
}

/// The copy of the photo at `path` made from `decoded`, its opening's own decode, where none is kept nor being made: what
/// its opening then reads on the copy decodes nothing.
pub fn keep_of(path: &Path, reading: &Reading, decoded: &Decoded) {
    let place = PLACE.read().ok().and_then(|p| p.clone());
    keep_of_in(place, path, reading, decoded);
}

fn keep_of_in(place: Option<(PathBuf, u64)>, path: &Path, reading: &Reading, decoded: &Decoded) {
    let l = &decoded.linear;
    // A copy's own decode reads a sensor too short for it whole, where the opening's halves every one.
    let same = decoded.full_width == l.width as f64 || l.width.max(l.height) >= PREVIEW_SIDE;
    let whole = oni_decode::route(path) == oni_decode::Branch::Mosaic && opening_side() == 0;
    let key = oni_decode::cache::key(path, &format!("{reading:?}"));
    let (Some((dir, cap)), Some(key), None, true, false) = (place, key, &reading.passes, same, whole) else { return };
    if let Some(_flight) = oni_decode::cache::Flight::free(&key).filter(|_| !file(&dir, &key).exists()) {
        made((&dir, cap), &key, decoded);
    }
}

const KIND: &str = "copy";

fn file(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{:016x}.{KIND}", hashed(key)))
}

/// `key` as a file's name holds it.
pub(crate) fn hashed(key: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    h.finish()
}

/// A copy written whole beside its name, then renamed: its head, then red, green and blue in half floats, row by row.
fn store(dir: &Path, key: &str, d: &Decoded) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let floats: Vec<f32> = d.linear.pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut halves = vec![f16::ZERO; floats.len()];
    halves.convert_from_f32_slice(&floats);
    let bytes: Vec<u8> = halves.iter().flat_map(|v| v.to_le_bytes()).collect();
    oni_settings::atomic::cached_with(&file(dir, key), |f| {
        f.write_all(&head(key, d))?;
        f.write_all(&bytes)
    })
}

/// What a copy's file opens with: the key it answers, then its size, its frame's whole width, how it was read and its seed.
fn head(key: &str, d: &Decoded) -> Vec<u8> {
    let undeclared = d.undeclared.map_or(0, |grey| 1 + u32::from(grey));
    let mut out = MAGIC.to_vec();
    out.extend((key.len() as u32).to_le_bytes());
    out.extend(key.as_bytes());
    out.extend(d.full_width.to_le_bytes());
    [d.linear.width as u32, d.linear.height as u32, undeclared, d.seed[0], d.seed[1]].iter().for_each(|v| out.extend(v.to_le_bytes()));
    out
}

/// The copy kept under `key`, its use noted so the oldest go first; none for another key's or a file cut short.
fn read(dir: &Path, key: &str) -> Option<Decoded> {
    let mut f = std::fs::File::options().read(true).write(true).open(file(dir, key)).ok()?;
    let mut named = vec![0u8; MAGIC.len() + 4 + key.len()];
    f.read_exact(&mut named).ok()?;
    let expected: Vec<u8> = [MAGIC, &(key.len() as u32).to_le_bytes()[..], key.as_bytes()].concat();
    if named != expected {
        return None;
    }
    let mut width = [0u8; 8];
    f.read_exact(&mut width).ok()?;
    let mut word = [0u8; 4];
    let mut next = || f.read_exact(&mut word).ok().map(|_| u32::from_le_bytes(word));
    let (w, h, undeclared, seed) = (next()? as usize, next()? as usize, next()?, [next()?, next()?]);
    let mut bytes = Vec::with_capacity(w * h * 6);
    f.read_to_end(&mut bytes).ok()?;
    if bytes.len() != w * h * 6 {
        return None;
    }
    let _ = f.set_modified(std::time::SystemTime::now());
    let bits: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    let mut floats = vec![0.0f32; bits.len()];
    bits.reinterpret_cast::<f16>().convert_to_f32_slice(&mut floats);
    let pixels = floats.chunks_exact(3).map(|p| [p[0], p[1], p[2], 1.0]).collect();
    Some(Decoded { linear: Linear { width: w, height: h, pixels }, full_width: f64::from_le_bytes(width), undeclared: (undeclared > 0).then_some(undeclared == 2), seed })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oni-copies-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn decoded() -> Decoded {
        let pixels = (0..12).map(|i| [i as f32 / 12.0, 0.18 + i as f32 * 0.01, 1.5 - i as f32 * 0.1, 1.0]).collect();
        Decoded { linear: Linear { width: 4, height: 3, pixels }, full_width: 8368.0, undeclared: Some(true), seed: [7, 4_000_000_000] }
    }

    /// A copy reads back within a half float's rounding, all it says of its file whole, under its own key alone.
    #[test]
    fn a_copy_reads_back_as_it_was_kept_and_only_under_its_own_key() {
        let dir = folder("round");
        let kept = decoded();
        store(&dir, "photo|a", &kept).unwrap();
        let back = read(&dir, "photo|a").expect("kept");
        assert_eq!((back.linear.width, back.linear.height, back.full_width, back.undeclared, back.seed), (4, 3, 8368.0, Some(true), kept.seed));
        let apart = |a: &Linear, b: &Linear| a.pixels.iter().flatten().zip(b.pixels.iter().flatten()).map(|(p, q)| (p - q).abs()).fold(0.0, f32::max);
        assert!(apart(&back.linear, &kept.linear) < 6e-4);
        // Twins: a file under another key's name, and one cut short, read nothing.
        std::fs::copy(file(&dir, "photo|a"), file(&dir, "photo|b")).unwrap();
        assert!(read(&dir, "photo|b").is_none());
        let whole = std::fs::read(file(&dir, "photo|a")).unwrap();
        std::fs::write(file(&dir, "photo|a"), &whole[..whole.len() - 2]).unwrap();
        assert!(read(&dir, "photo|a").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A photo asked while another thread decodes it waits for that decode and reads back what it kept.
    #[test]
    fn a_photo_being_decoded_is_waited_for() {
        let dir = folder("flight");
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("photo.tif");
        oni_fixtures::tiff::pixels_tiff(&photo, 60, 40, |_, _| [0.21; 3]);
        let key = |reading: &Reading| oni_decode::cache::key(&photo, &format!("{reading:?}")).unwrap();
        let ask = |reading: Reading| {
            let (photo, kept) = (photo.clone(), dir.join("kept"));
            let (said, heard) = std::sync::mpsc::channel();
            std::thread::spawn(move || said.send(kept_in(Some((kept, 1 << 30)), &photo, reading).unwrap().full_width));
            heard
        };
        let flight = oni_decode::cache::Flight::take(&key(&Reading::default()));
        let waits = ask(Reading::default());
        // Twin: the same photo read another way waits for nothing.
        let other = ask(Reading { slide: true, ..Reading::default() });
        assert_eq!(other.recv_timeout(std::time::Duration::from_secs(5)), Ok(60.0));
        assert!(waits.recv_timeout(std::time::Duration::from_millis(200)).is_err());
        store(&dir.join("kept"), &key(&Reading::default()), &decoded()).unwrap();
        drop(flight);
        assert_eq!(waits.recv_timeout(std::time::Duration::from_secs(5)), Ok(8368.0), "read back, never decoded again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The copy an opening's own decode gives is the one a decode of its own gives, a mosaic halved both times.
    #[test]
    fn an_opening_s_decode_gives_the_copy_a_decode_of_its_own_gives() {
        let dir = folder("opened");
        std::fs::create_dir_all(&dir).unwrap();
        let (long, short, scan) = (dir.join("long.dng"), dir.join("short.dng"), dir.join("scan.tif"));
        oni_fixtures::dng::mosaic_dng_of(&long, 2 * PREVIEW_SIDE + 40, 48);
        oni_fixtures::dng::mosaic_dng_of(&short, 1200, 48);
        oni_fixtures::tiff::pixels_tiff(&scan, 1600, 800, |x, _| if x < 800 { [0.21; 3] } else { [0.63; 3] });
        let place = |name: &str| Some((dir.join(name), 1 << 30));
        let given = |photo: &Path| {
            let reading = Reading::default();
            keep_of_in(place("opened"), photo, &reading, &decode(photo, reading.clone()).unwrap());
            read(&dir.join("opened"), &oni_decode::cache::key(photo, &format!("{reading:?}")).unwrap())
        };
        for photo in [&long, &scan] {
            let (opened, own) = (given(photo).expect("kept"), kept_in(place("own"), photo, Reading::default()).unwrap());
            assert_eq!((opened.linear.width, opened.full_width, opened.seed), (own.linear.width, own.full_width, own.seed));
            assert!(opened.linear.pixels == own.linear.pixels, "{photo:?}");
        }
        // Twin: a sensor whose half is shorter than a copy's own decode reads whole there, so its opening gives none.
        assert!(given(&short).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A photo asked twice is decoded once, its second answer read from its copy; rewritten since, it is decoded again.
    #[test]
    fn a_photo_is_decoded_once_then_read_from_its_copy() {
        let dir = folder("once");
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("photo.tif");
        oni_fixtures::tiff::pixels_tiff(&photo, 1600, 800, |x, _| if x < 800 { [0.21; 3] } else { [0.63; 3] });
        let kept = dir.join("kept");
        let of = |path: &Path, reading: Reading| kept_in(Some((kept.clone(), 1 << 30)), path, reading);
        let first = of(&photo, Reading::default()).expect("decoded");
        assert_eq!(of(&photo, Reading::default()).unwrap().linear.pixels, first.linear.pixels, "read back as it was first given");
        assert_eq!((first.linear.width, first.linear.height, first.full_width), (SIDE as usize, 700, 1600.0));
        // The copy marked by hand: only a read of it can answer so.
        let key = oni_decode::cache::key(&photo, &format!("{:?}", Reading::default())).unwrap();
        store(&kept, &key, &decoded()).unwrap();
        assert_eq!(of(&photo, Reading::default()).unwrap().full_width, 8368.0);
        // Twin: the same photo read another way, and the photo rewritten, are decoded.
        assert_eq!(of(&photo, Reading { slide: true, ..Reading::default() }).unwrap().full_width, 1600.0);
        oni_fixtures::tiff::pixels_tiff(&photo, 1500, 750, |_, _| [0.4; 3]);
        assert_eq!(of(&photo, Reading::default()).unwrap().full_width, 1500.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
