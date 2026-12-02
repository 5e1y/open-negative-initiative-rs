//! A scanned frame's file: 16-bit RGB LinearRaw, so the decode reads the scanner's samples as they
//! are. A plain RGB TIFF naming no profile would be read through the sRGB curve.

use crate::{Error, Exposure, Film, Job, Metered};
use oni_library::paths::composed;
use oni_library::roll_folder::rename_new;
use oni_settings::atomic;
use oni_settings::sidecar::identity::in_cloud;
use std::fs::{File, Metadata};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const ENTRIES: u32 = 15;
const DIRECTORY_AT: u32 = 8;
const BITS_AT: u32 = DIRECTORY_AT + 2 + ENTRIES * 12 + 4;
const RESOLUTION_AT: u32 = BITS_AT + 6;
const SHOT_AT: u32 = RESOLUTION_AT + 8;

/// A private tag, which a reader that does not know it passes over.
const SHOT: u16 = 65000;
/// Longer than any scan's own words: what claims more is not one.
const SHOT_MOST: u32 = 512;

const ASCII: u16 = 2;
const SHORT: u16 = 3;
const LONG: u16 = 4;
const RATIONAL: u16 = 5;

/// One frame in the scanner's planes, red, green and blue; `stride` runs past `width` on a short pass.
pub struct Frame<'a> {
    pub planes: [&'a [u16]; 3],
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub dpi: u32,
}

/// What a scan was exposed by, kept in its own file so the roll's later strips take the same exposure.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub scanner: String,
    pub film: Film,
    pub metered: Metered,
    pub exposure: Exposure,
}

const WORDS: &str = "ONI scan 1";

impl Shot {
    fn words(&self) -> Vec<u8> {
        let film = if self.film == Film::ColourNegative { "colour" } else { "bw" };
        let metered = if self.metered == Metered::Together { "together" } else { "separately" };
        let e = self.exposure;
        let [r, g, b, i] = [e.red, e.green, e.blue, e.infrared].map(|v| v.unwrap_or(0));
        // Padded to an even length, so the samples after it start on one.
        let mut words = format!("{WORDS}|{}|{film}|{metered}|{r}|{g}|{b}|{i}\0", self.scanner.replace('|', " ")).into_bytes();
        words.resize(words.len().next_multiple_of(2), 0);
        words
    }

    fn read(words: &str) -> Option<Shot> {
        let parts: Vec<&str> = words.trim_end_matches('\0').split('|').collect();
        let [WORDS, scanner, film, metered, exposures @ ..] = parts.as_slice() else { return None };
        let film = match *film {
            "colour" => Film::ColourNegative,
            "bw" => Film::BlackAndWhite,
            _ => return None,
        };
        let metered = match *metered {
            "together" => Metered::Together,
            "separately" => Metered::Separately,
            _ => return None,
        };
        let values = exposures.iter().map(|v| v.parse::<u32>().ok()).collect::<Option<Vec<_>>>()?;
        let [red, green, blue, infrared] = values[..] else { return None };
        let [red, green, blue, infrared] = [red, green, blue, infrared].map(|v| (v > 0).then_some(v));
        Some(Shot { scanner: scanner.to_string(), film, metered, exposure: Exposure { red, green, blue, infrared } })
    }
}

/// What the scan at `path` was exposed by; none for any file but a scan's own.
pub fn shot(path: &Path) -> Option<Shot> {
    let mut file = File::open(path).ok()?;
    let mut head = [0u8; 10];
    file.read_exact(&mut head).ok()?;
    if head[..4] != *b"II*\0" || head[4..8] != DIRECTORY_AT.to_le_bytes() {
        return None;
    }
    let mut directory = vec![0u8; usize::from(u16::from_le_bytes([head[8], head[9]])) * 12];
    file.read_exact(&mut directory).ok()?;
    let long = |e: &[u8], at: usize| u32::from_le_bytes([e[at], e[at + 1], e[at + 2], e[at + 3]]);
    let entry = directory.chunks(12).find(|e| e[..2] == SHOT.to_le_bytes() && e[2..4] == ASCII.to_le_bytes())?;
    let (length, at) = (long(entry, 4), long(entry, 8));
    if !(5..=SHOT_MOST).contains(&length) {
        return None;
    }
    let mut words = vec![0u8; length as usize];
    file.seek(SeekFrom::Start(u64::from(at))).ok()?;
    file.read_exact(&mut words).ok()?;
    Shot::read(std::str::from_utf8(&words).ok()?)
}

/// Whether the cloud keeps a file's bytes away, injectable so a check can say one is.
type Away<'a> = &'a dyn Fn(&Path, &Metadata) -> bool;

/// `folder`'s TIFFs on the disk, in their names' order, and whether another was left out, its bytes in the cloud:
/// opening one downloads it whole, and opening a pipe never returns.
fn scans(folder: &Path, away: Away) -> (Vec<PathBuf>, bool) {
    let listing = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let (mut local, mut left) = (Vec::new(), false);
    for path in listing.map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("tif"))) {
        match std::fs::metadata(&path) {
            Ok(m) if m.is_file() && away(&path, &m) => left = true,
            Ok(m) if m.is_file() => local.push(path),
            _ => {}
        }
    }
    local.sort();
    (local, left)
}

/// What the first of `folder`'s scans on the disk was exposed by.
pub fn first_shot(folder: &Path) -> Option<Shot> {
    scans(folder, &|_, m| in_cloud(m)).0.iter().find_map(|p| shot(p))
}

/// The exposure `job`'s roll was begun at, on this scanner and the same film exposed alike, which `job` then takes: one
/// with its infrared where `job` reads it, else its colours alone. `Error::Away` when only a scan in the cloud may hold
/// it: metered anew, the roll would take two exposures.
pub fn earlier(job: &Job, scanner: &str) -> Result<Option<Exposure>, Error> {
    earlier_among(job, scanner, &|_, m| in_cloud(m))
}

fn earlier_among(job: &Job, scanner: &str, away: Away) -> Result<Option<Exposure>, Error> {
    let alike = |s: &Shot| s.scanner == scanner.replace('|', " ") && s.film == job.film && s.metered == job.metered;
    let colours = |e: &Exposure| e.red.is_some() && e.green.is_some() && e.blue.is_some();
    if !job.holds() {
        return Ok(None);
    }
    let (local, left) = scans(&job.folder, away);
    let found: Vec<Exposure> = local.iter().filter_map(|p| shot(p)).filter(alike).map(|s| s.exposure).filter(colours).collect();
    match found.iter().find(|e| !job.infrared() || e.infrared.is_some()).or(found.first()).copied() {
        None if left => Err(Error::Away),
        found => Ok(found),
    }
}

/// A name as the disks that tell neither its case nor its accents' spelling apart compare it.
fn folded(name: &str) -> String {
    composed(&composed(name).to_lowercase()).into_owned()
}

/// The number after the highest of `name`'s scans in `folder`: a strip follows the one before it, never filling the
/// place of a scan taken out. The roll's name may be spelled otherwise than its scans'.
pub fn next(folder: &Path, name: &str) -> usize {
    let listing = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let name = folded(name);
    let number = |file: &str| folded(file).strip_prefix(name.as_str())?.strip_prefix(' ')?.strip_suffix(".tif")?.parse::<usize>().ok();
    listing.filter_map(|e| number(&e.file_name().to_string_lossy())).max().map_or(1, |n| n.saturating_add(1))
}

/// The first `<name> <n>.tif` free in `folder` from `from` up, with its number: no scan replaces a file.
pub fn free(folder: &Path, name: &str, from: usize) -> (PathBuf, usize) {
    let mut n = from;
    loop {
        let path = folder.join(format!("{name} {n:02}.tif"));
        if std::fs::symlink_metadata(&path).is_err() {
            return (path, n);
        }
        n += 1;
    }
}

/// A hidden name in `folder` no other save takes, in this ONI or another.
fn staging(folder: &Path) -> PathBuf {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    folder.join(format!(".oni-scan-{}-{now}-{}.tmp", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)))
}

/// `frame` saved as `<name> <n>.tif`, the first free from `from` up, with its path and number: written once, then
/// named without ever replacing a file, another ONI scanning into the same folder included.
pub fn add(folder: &Path, name: &str, from: usize, frame: &Frame, shot: &Shot) -> io::Result<(PathBuf, usize)> {
    let staged = staging(folder);
    write(&staged, frame, shot)?;
    landed(&staged, folder, name, from, &rename_new).inspect_err(|_| {
        let _ = std::fs::remove_file(&staged);
    })
}

/// `staged` named through `rename`, which a check makes meet a name just taken: only then is the next one tried.
fn landed(staged: &Path, folder: &Path, name: &str, from: usize, rename: &dyn Fn(&Path, &Path) -> io::Result<()>) -> io::Result<(PathBuf, usize)> {
    let mut from = from;
    loop {
        let (path, number) = free(folder, name, from);
        match rename(staged, &path) {
            Ok(()) => return Ok((path, number)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => from = number + 1,
            Err(e) => return Err(e),
        }
    }
}

/// `frame` written whole, then named: the folder's watch never meets half a scan.
pub fn write(path: &Path, frame: &Frame, shot: &Shot) -> io::Result<()> {
    let words = shot.words();
    let samples_at = SHOT_AT + words.len() as u32;
    let too_large = || io::Error::new(io::ErrorKind::InvalidInput, "the frame passes a TIFF's 4 GB");
    let bytes = frame.width.checked_mul(frame.height).and_then(|n| n.checked_mul(6)).and_then(|n| u32::try_from(n).ok());
    let bytes = bytes.filter(|n| n.checked_add(samples_at).is_some()).ok_or_else(too_large)?;
    let (width, height) = (frame.width as u32, frame.height as u32);
    atomic::write_with(path, |file| {
        let mut out = BufWriter::new(file);
        out.write_all(b"II")?;
        out.write_all(&42u16.to_le_bytes())?;
        out.write_all(&DIRECTORY_AT.to_le_bytes())?;
        let entries: [(u16, u16, u32, u32); ENTRIES as usize] = [
            (254, LONG, 1, 0),
            (256, LONG, 1, width),
            (257, LONG, 1, height),
            (258, SHORT, 3, BITS_AT),
            (259, SHORT, 1, 1),
            (262, SHORT, 1, 34892),
            (273, LONG, 1, samples_at),
            (277, SHORT, 1, 3),
            (278, LONG, 1, height),
            (279, LONG, 1, bytes),
            (282, RATIONAL, 1, RESOLUTION_AT),
            (283, RATIONAL, 1, RESOLUTION_AT),
            (284, SHORT, 1, 1),
            (296, SHORT, 1, 2),
            (SHOT, ASCII, words.len() as u32, SHOT_AT),
        ];
        out.write_all(&(ENTRIES as u16).to_le_bytes())?;
        for (tag, kind, count, value) in entries {
            out.write_all(&tag.to_le_bytes())?;
            out.write_all(&kind.to_le_bytes())?;
            out.write_all(&count.to_le_bytes())?;
            // Little-endian, so a lone SHORT lies in the value's first two bytes.
            out.write_all(&value.to_le_bytes())?;
        }
        out.write_all(&0u32.to_le_bytes())?;
        for _ in 0..3 {
            out.write_all(&16u16.to_le_bytes())?;
        }
        out.write_all(&frame.dpi.to_le_bytes())?;
        out.write_all(&1u32.to_le_bytes())?;
        out.write_all(&words)?;
        let mut row = Vec::with_capacity(frame.width * 6);
        for y in 0..frame.height {
            row.clear();
            let at = y * frame.stride;
            for x in at..at + frame.width {
                for plane in &frame.planes {
                    row.extend_from_slice(&plane[x].to_le_bytes());
                }
            }
            out.write_all(&row)?;
        }
        out.flush()
    })
}

#[cfg(test)]
mod tests;
