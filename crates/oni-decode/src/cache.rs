//! Full decodes kept on disk: the camera's 16-bit window and the matrix that turns it into floats, so
//! a frame opened again skips LibRaw's demosaic (0.9 s a 24 Mpx frame) for a read and the conversion.

use crate::shade::Shade;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::{Duration, SystemTime};

/// Where decodes are kept and the bytes they may take; none keeps nothing.
static PLACE: RwLock<Option<(PathBuf, u64)>> = RwLock::new(None);

const MAGIC: &[u8; 8] = b"ONIDEC1\0";

/// The decoder's own code (`stamp.rs`), so a change to how a file is read never serves an older decode.
const CODE: &str = env!("ONI_DECODE_STAMP");

/// Keeps full decodes in `dir`, the oldest let go past `cap` bytes.
pub fn keep_in(dir: PathBuf, cap: u64) {
    if let Ok(mut p) = PLACE.write() {
        *p = Some((dir, cap));
    }
}

/// The keys whose decode a thread runs now: another asking one waits for it and reads it back, never LibRaw twice.
static FLYING: (std::sync::Mutex<Vec<String>>, std::sync::Condvar) = (std::sync::Mutex::new(Vec::new()), std::sync::Condvar::new());

/// `key`'s decode held as this thread's until dropped, once no other thread's runs.
pub struct Flight(String);

impl Flight {
    pub fn take(key: &str) -> Flight {
        let mut flying = Flight::landed(key);
        flying.push(key.to_string());
        Flight(key.to_string())
    }

    /// Returns once no thread runs `key`'s decode, taking nothing.
    pub(crate) fn landed(key: &str) -> std::sync::MutexGuard<'static, Vec<String>> {
        let (lock, turn) = &FLYING;
        let mut flying = lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        while flying.iter().any(|k| k == key) {
            flying = turn.wait(flying).unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        flying
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        let (lock, turn) = &FLYING;
        lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|k| *k != self.0);
        turn.notify_all();
    }
}

/// A decode as kept: its window's pixels, three channels a pixel, and how they are turned and converted.
pub(crate) struct Kept {
    pub width: usize,
    pub height: usize,
    pub flip: i32,
    pub factor: usize,
    pub matrix: [[f32; 3]; 3],
    pub ceiling: [f32; 3],
    pub shade: Option<Shade>,
    pub raw: Vec<u16>,
}

/// The file's identity and the reading asked of it; `None` when the file cannot be looked at.
pub fn key(path: &Path, reading: &str) -> Option<String> {
    let m = std::fs::metadata(path).ok()?;
    let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(format!("{CODE}|{}|{}|{at}|{reading}", path.display(), m.len()))
}

pub(crate) fn file(dir: &Path, key: &str) -> PathBuf {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    dir.join(format!("{:016x}.decode", h.finish()))
}

fn place() -> Option<PathBuf> {
    PLACE.read().ok()?.as_ref().map(|(dir, _)| dir.clone())
}

/// The decode kept under `key`, its use noted so the oldest go first.
pub(crate) fn read(key: &str) -> Option<Kept> {
    read_in(&place()?, key)
}

/// Whether a decode is kept under `key`, its use noted as a read notes it; none of its pixels is read.
pub(crate) fn holds(key: &str) -> bool {
    place().is_some_and(|dir| holds_in(&dir, key))
}

/// A file whose head names `key` is whole, as `store` writes beside it and renames.
fn holds_in(dir: &Path, key: &str) -> bool {
    opened(dir, key).map(|(_, at, _)| used(&at)).is_some()
}

fn read_in(dir: &Path, key: &str) -> Option<Kept> {
    let (mut f, at, mut kept) = opened(dir, key)?;
    // Read a row at a time into the samples, so no second copy of the window is ever held.
    let mut raw = Vec::with_capacity(kept.width * kept.height * 3);
    let mut row = vec![0u8; kept.width * 6];
    for _ in 0..kept.height {
        f.read_exact(&mut row).ok()?;
        raw.extend(row.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])));
    }
    used(&at);
    kept.raw = raw;
    Some(kept)
}

/// Dated now so `trim` lets it go last; Windows dates a file only through a handle opened for writing.
fn used(at: &Path) {
    if let Ok(w) = std::fs::File::options().write(true).open(at) {
        let _ = w.set_modified(SystemTime::now());
    }
}

/// The file kept under `key` read past its head, with its path and that head, no samples; none when no head names `key`.
fn opened(dir: &Path, key: &str) -> Option<(std::fs::File, PathBuf, Kept)> {
    let at = file(dir, key);
    let mut f = std::fs::File::open(&at).ok()?;
    let mut head = [0u8; 8];
    f.read_exact(&mut head).ok()?;
    if &head != MAGIC {
        return None;
    }
    let mut word = [0u8; 4];
    let mut next = |f: &mut std::fs::File| f.read_exact(&mut word).ok().map(|_| u32::from_le_bytes(word));
    let length = next(&mut f)? as usize;
    let mut kept_key = vec![0u8; length];
    f.read_exact(&mut kept_key).ok()?;
    if kept_key != key.as_bytes() {
        return None;
    }
    let (width, height, flip, factor) = (next(&mut f)? as usize, next(&mut f)? as usize, next(&mut f)? as i32, next(&mut f)? as usize);
    let mut matrix = [[0.0f32; 3]; 3];
    for v in matrix.iter_mut().flatten() {
        *v = f32::from_bits(next(&mut f)?);
    }
    let mut ceiling = [0.0f32; 3];
    for v in &mut ceiling {
        *v = f32::from_bits(next(&mut f)?);
    }
    let (points, columns) = (next(&mut f)? as usize, next(&mut f)? as usize);
    let shade = if points == 0 {
        None
    } else {
        let mut reals = |n: usize| (0..n).map(|_| next(&mut f).map(f32::from_bits)).collect::<Option<Vec<f32>>>();
        let place = reals(4)?;
        let gains = reals(points * 3)?.chunks_exact(3).map(|g| [g[0], g[1], g[2]]).collect();
        Some(Shade { columns, place: [[place[0], place[1]], [place[2], place[3]]], gains })
    };
    Some((f, at, Kept { width, height, flip, factor, matrix, ceiling, shade, raw: Vec::new() }))
}

/// Writes a decode's `rows` under `key` straight from the decoder's buffer, then lets the oldest
/// decodes go past the cap; a copy for a writer thread would hold another 145 MB.
pub(crate) fn write<'a>(key: &str, head: &Kept, rows: impl Iterator<Item = &'a [u16]>) {
    let Some((dir, cap)) = PLACE.read().ok().and_then(|p| p.clone()) else { return };
    store(&dir, key, head, rows);
    trim(&dir, "decode", cap);
}

/// The decode written whole beside its name, then renamed, so a reader never meets half a file;
/// `head`'s samples are not read, `rows` are.
fn store<'a>(dir: &Path, key: &str, kept: &Kept, rows: impl Iterator<Item = &'a [u16]>) {
    let _ = std::fs::create_dir_all(dir);
    let _ = oni_settings::atomic::cached_with(&file(dir, key), |f| {
        let mut out = std::io::BufWriter::new(f);
        out.write_all(MAGIC)?;
        out.write_all(&(key.len() as u32).to_le_bytes())?;
        out.write_all(key.as_bytes())?;
        for v in [kept.width as u32, kept.height as u32, kept.flip as u32, kept.factor as u32] {
            out.write_all(&v.to_le_bytes())?;
        }
        for v in kept.matrix.iter().flatten().chain(&kept.ceiling) {
            out.write_all(&v.to_bits().to_le_bytes())?;
        }
        // The grid's points, none for a file that carries no gain map, and its columns; then its place and its gains.
        let (points, columns) = kept.shade.as_ref().map_or((0, 0), |s| (s.gains.len() as u32, s.columns as u32));
        for v in [points, columns] {
            out.write_all(&v.to_le_bytes())?;
        }
        for v in kept.shade.iter().flat_map(|s| s.place.iter().flatten().chain(s.gains.iter().flatten())) {
            out.write_all(&v.to_bits().to_le_bytes())?;
        }
        let mut bytes = Vec::with_capacity(kept.width * 6);
        for row in rows {
            bytes.clear();
            bytes.extend(row.iter().flat_map(|v| v.to_le_bytes()));
            out.write_all(&bytes)?;
        }
        out.flush()
    });
}

/// A temporary older than this is a writer's that stopped: a whole decode is written in seconds.
const STALE_TEMPORARY: Duration = Duration::from_secs(600);

/// The oldest of the folder's files named `.kind` let go until they hold `cap` bytes at most, and stale temporaries with
/// them; the folder is the caller's alone.
pub fn trim(dir: &Path, kind: &str, cap: u64) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    let mut kept: Vec<(SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter(|e| {
            let kept = e.path();
            // `part` is the temporary of builds before the shared writer, which share this folder.
            if kept.extension().is_some_and(|x| x == "tmp" || x == "part") {
                let at = e.metadata().and_then(|m| m.modified());
                if at.is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > STALE_TEMPORARY)) {
                    let _ = std::fs::remove_file(&kept);
                }
                return false;
            }
            kept.extension().is_some_and(|x| x == kind)
        })
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    kept.sort_by_key(|k| std::cmp::Reverse(k.0));
    let mut total = 0;
    for (_, len, decode) in kept {
        total += len;
        if total > cap {
            let _ = std::fs::remove_file(decode);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oni-decode-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_decode_running_holds_back_the_same_one_and_no_other() {
        use std::sync::mpsc;
        let first = Flight::take("frame|flying");
        let (said, heard) = mpsc::channel();
        let waiter = std::thread::spawn(move || {
            let _second = Flight::take("frame|flying");
            said.send(()).unwrap();
        });
        // Twin: another key's decode goes at once beside it.
        drop(Flight::take("frame|other"));
        assert!(heard.recv_timeout(Duration::from_millis(200)).is_err(), "the same decode waits");
        drop(first);
        assert!(heard.recv_timeout(Duration::from_secs(5)).is_ok(), "and goes once the first is done");
        waiter.join().unwrap();
    }

    #[test]
    fn a_decode_kept_reads_back_bit_for_bit_and_only_under_its_own_key() {
        let dir = temporary("round");
        let raw: Vec<u16> = (0..4 * 3 * 3).map(|i| (i * 2731 % 65536) as u16).collect();
        let matrix = [[1.25, -0.5, 0.125], [0.0, 1.0, 0.0], [-0.0625, 0.25, 0.8125]];
        let shade = Shade { columns: 2, place: [[0.25, 0.125], [0.5, -0.25]], gains: vec![[1.0, 1.5, 2.0], [2.0, 1.25, 4.0]] };
        let kept = Kept { width: 4, height: 3, flip: 6, factor: 1, matrix, ceiling: [1.0, 0.5, 0.8], shade: Some(shade.clone()), raw: Vec::new() };
        store(&dir, "frame|a", &kept, raw.chunks(12));
        let back = read_in(&dir, "frame|a").expect("kept");
        assert_eq!((back.width, back.height, back.flip, back.factor, back.matrix, back.ceiling, back.shade), (4, 3, 6, 1, matrix, kept.ceiling, Some(shade)));
        assert_eq!(back.raw, raw);
        // Twin: another reading of the same file finds nothing, and a file whose bytes moved reads otherwise.
        assert!(read_in(&dir, "frame|b").is_none());
        let at = file(&dir, "frame|a");
        let mut bytes = std::fs::read(&at).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0x40;
        std::fs::write(&at, bytes).unwrap();
        assert_ne!(read_in(&dir, "frame|a").expect("kept").raw, raw);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stale_temporary_goes_and_a_write_in_flight_stays() {
        let dir = temporary("parts");
        std::fs::create_dir_all(&dir).unwrap();
        let (stale, former, fresh) = (dir.join(".oni-0123456789abcdef-0.tmp"), dir.join("0123456789abcdef.1-0.part"), dir.join(".oni-0123456789abcdef-1.tmp"));
        for p in [&stale, &former, &fresh] {
            std::fs::write(p, b"half a decode").unwrap();
        }
        let old = SystemTime::now() - STALE_TEMPORARY - Duration::from_secs(60);
        for p in [&stale, &former] {
            std::fs::File::options().write(true).open(p).unwrap().set_modified(old).unwrap();
        }
        trim(&dir, "decode", u64::MAX);
        assert!(!stale.exists() && !former.exists(), "a writer stopped long ago leaves nothing");
        // Twin: a temporary still being written stays.
        assert!(fresh.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_decode_stopped_midway_leaves_the_kept_one_whole() {
        let dir = temporary("stopped");
        let kept = Kept { width: 2, height: 2, flip: 0, factor: 1, matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], ceiling: [1.0, 0.5, 0.8], shade: None, raw: Vec::new() };
        let samples = vec![7u16; 12];
        store(&dir, "frame", &kept, samples.chunks(6));
        let failing = std::iter::once(&samples[..6]).chain(std::iter::from_fn(|| panic!("the decoder stopped")));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| store(&dir, "frame", &kept, failing))).is_err());
        assert_eq!(read_in(&dir, "frame").expect("kept").raw, samples);
        // Twin: the temporary left by the stop is taken by the next write of the frame.
        let names = || std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(names(), 2, "the stopped write's temporary is there");
        store(&dir, "frame", &kept, samples.chunks(6));
        assert_eq!(names(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_decode_read_back_is_dated_as_used() {
        let dir = temporary("used");
        let kept = Kept { width: 1, height: 1, flip: 0, factor: 1, matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], ceiling: [1.0, 0.5, 0.8], shade: None, raw: Vec::new() };
        let old = SystemTime::now() - Duration::from_secs(3600);
        for key in ["read", "left"] {
            store(&dir, key, &kept, [[1u16, 2, 3]].iter().map(|r| &r[..]));
            std::fs::File::options().write(true).open(file(&dir, key)).unwrap().set_modified(old).unwrap();
        }
        assert!(read_in(&dir, "read").is_some());
        let dated = |key| std::fs::metadata(file(&dir, key)).unwrap().modified().unwrap();
        assert!(dated("read") > old + Duration::from_secs(1800), "the use is noted");
        // Twin: a decode not read keeps its date.
        assert_eq!(dated("left"), old);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_decode_held_is_dated_as_used_and_only_under_its_own_key() {
        let dir = temporary("held");
        let kept = Kept { width: 1, height: 1, flip: 0, factor: 1, matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], ceiling: [1.0, 0.5, 0.8], shade: None, raw: Vec::new() };
        store(&dir, "frame|a", &kept, [[1u16, 2, 3]].iter().map(|r| &r[..]));
        // The same bytes under another reading's name: their head names "frame|a".
        std::fs::copy(file(&dir, "frame|a"), file(&dir, "frame|b")).unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        for key in ["frame|a", "frame|b"] {
            std::fs::File::options().write(true).open(file(&dir, key)).unwrap().set_modified(old).unwrap();
        }
        assert!(holds_in(&dir, "frame|a"));
        let dated = |key| std::fs::metadata(file(&dir, key)).unwrap().modified().unwrap();
        assert!(dated("frame|a") > old + Duration::from_secs(1800), "the use is noted");
        // Twin: a file whose head names another key is not held and keeps its date, and a key never kept is not held.
        assert!(!holds_in(&dir, "frame|b"));
        assert_eq!(dated("frame|b"), old);
        assert!(!holds_in(&dir, "frame|c"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_oldest_decodes_go_first_past_the_cap() {
        let dir = temporary("trim");
        let kept = Kept { width: 10, height: 10, flip: 0, factor: 1, matrix: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], ceiling: [1.0, 0.5, 0.8], shade: None, raw: Vec::new() };
        for (i, key) in ["old", "mid", "new"].iter().enumerate() {
            let samples = vec![i as u16; 300];
            store(&dir, key, &kept, samples.chunks(30));
            let at = std::time::SystemTime::now() - std::time::Duration::from_secs(100 - 10 * i as u64);
            std::fs::File::options().write(true).open(file(&dir, key)).unwrap().set_modified(at).unwrap();
        }
        let one = std::fs::metadata(file(&dir, "new")).unwrap().len();
        trim(&dir, "decode", 2 * one);
        assert!(read_in(&dir, "old").is_none(), "the oldest went");
        assert!(read_in(&dir, "mid").is_some() && read_in(&dir, "new").is_some(), "twin: the two newest stay");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
