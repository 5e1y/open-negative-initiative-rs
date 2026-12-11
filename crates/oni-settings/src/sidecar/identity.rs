//! The original a sidecar was written for, by its print (the library's fingerprint): a namesake copied
//! in later, another body's or a reset counter's, never adopts its settings.

use crate::document::{self, Document, Envelope, Original};
use crate::migrate;
use crate::modes::{ConversionMode, Medal};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{File, Metadata};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

const BLOCK: usize = 16 * 1024;
const FRACTIONS: [f64; 3] = [0.25, 0.5, 0.75];

/// `SF_DATALESS`: iCloud keeps the file's bytes away until it is read.
#[cfg(target_os = "macos")]
const DATALESS: u32 = 0x4000_0000;
/// `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`, `RECALL_ON_OPEN` and `OFFLINE`: OneDrive's placeholders.
#[cfg(windows)]
const PLACEHOLDER: u32 = 0x0040_0000 | 0x0004_0000 | 0x0000_1000;

/// A file whose bytes live in the cloud: reading a block of it downloads it whole, so it is not
/// stamped until it is opened.
pub fn in_cloud(metadata: &std::fs::Metadata) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        if metadata.st_flags() & DATALESS != 0 {
            return true;
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & PLACEHOLDER != 0 {
            return true;
        }
    }
    let _ = metadata;
    false
}

/// FNV-1a over a block at each of `fractions` of the file, `"0"` for an empty one; `None` when the
/// file or a block refuses to be read.
pub fn digest_at(path: &Path, size: i64, fractions: &[f64]) -> Option<String> {
    let mut file = File::open(path).ok()?;
    if size <= 0 {
        return Some("0".into());
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for fraction in fractions {
        let offset = (size as f64 - BLOCK as f64).min(size as f64 * fraction).max(0.0) as u64;
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut data = Vec::with_capacity(BLOCK);
        (&mut file).take(BLOCK as u64).read_to_end(&mut data).ok()?;
        for byte in data {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    Some(format!("{hash:x}"))
}

/// A file as a stat sees it, its size, date and identity: a file put in its place is another inode, or on Windows another
/// creation time, and an edit in place moves its date; one keeping both size and date is no edit a photo meets.
type Seen = (u64, Option<SystemTime>, u64);

fn seen(metadata: &Metadata) -> Seen {
    #[cfg(unix)]
    let identity = std::os::unix::fs::MetadataExt::ino(metadata);
    #[cfg(windows)]
    let identity = std::os::windows::fs::MetadataExt::creation_time(metadata);
    #[cfg(not(any(unix, windows)))]
    let identity = 0;
    (metadata.len(), metadata.modified().ok(), identity)
}

/// Each file's print and last block once read, kept while a stat sees the same file: a write, an undo or the index
/// tells a photo by them without reading its original again.
#[derive(Clone, Default)]
struct Kept {
    seen: Option<Seen>,
    print: Option<(String, Option<String>)>,
    /// The last block's digest, `None` inside for one too uniform to tell a photo.
    tail: Option<Option<String>>,
}

static KEPT: LazyLock<Mutex<HashMap<PathBuf, Kept>>> = LazyLock::new(Mutex::default);

/// What is kept for `path` as `seen`; a file seen otherwise keeps nothing.
fn kept(path: &Path, seen: Seen) -> Kept {
    let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    kept.get(path).filter(|k| k.seen == Some(seen)).cloned().unwrap_or_default()
}

fn keep(path: &Path, seen: Seen, lay: impl FnOnce(&mut Kept)) {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    let entry = kept.entry(path.to_path_buf()).or_default();
    if entry.seen != Some(seen) {
        *entry = Kept { seen: Some(seen), ..Kept::default() };
    }
    lay(entry);
}

/// `path`'s stat, none for a file unseen or kept away by the cloud.
fn stat(path: &Path) -> Option<Metadata> {
    let _wait = crate::waits::wait("identity::stat");
    std::fs::metadata(path).ok().filter(|m| !in_cloud(m))
}

/// A file's print, `size-date-digest`, as Swift's `Relink` spells it: `no-date` fills the date's
/// place, so it cannot collide with one. `None` for a file unread or kept away by the cloud.
pub fn print(path: &Path) -> Option<(String, Option<String>)> {
    let metadata = stat(path)?;
    let seen = seen(&metadata);
    if let Some(print) = kept(path, seen).print {
        return Some(print);
    }
    let _wait = crate::waits::wait("identity::print");
    let size = metadata.len() as i64;
    let digest = digest_at(path, size, &FRACTIONS)?;
    let date = crate::exif::capture_date(path);
    let print = (format!("{size}-{}-{digest}", date.as_deref().unwrap_or("no-date")), date);
    keep(path, seen, |k| k.print = Some(print.clone()));
    Some(print)
}

/// A print's date and digest; its size moves with any edit, so it is left out of the comparison.
fn parts(print: &str) -> Option<(&str, &str)> {
    let (_, rest) = print.split_once('-')?;
    let (date, digest) = rest.rsplit_once('-')?;
    Some((date, digest))
}

/// The grain's arrangement on `path`'s photo, FNV-1a over its print's date and digest: never its name
/// or size, so a rename or a move keeps it. `None` for a file unread or kept away by the cloud.
pub fn seed(path: &Path) -> Option<[u32; 2]> {
    let (print, _) = print(path)?;
    let (date, digest) = parts(&print)?;
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in date.bytes().chain(*b"-").chain(digest.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    Some([hash as u32, (hash >> 32) as u32])
}

/// Whether `stored` was written for another file than one printed `now`: two dates and two digests,
/// as a date set right in place keeps its bytes, a file saved over its date; no date is never foreign.
/// A last block alike (`tail`) is the same photo whose date a tool set right by writing it anew.
pub fn foreign(stored: &Original, now: Option<&str>, tail: impl FnOnce() -> Option<String>) -> bool {
    let (Some(was), Some(now)) = (parts(&stored.print), now.and_then(parts)) else { return false };
    let dated = |d: &str| d != "no-date";
    let apart = dated(was.0) && dated(now.0) && was.0 != now.0 && was.1 != now.1;
    apart && stored.tail.as_deref().is_none_or(|was| tail().as_deref() != Some(was))
}

/// Where a sidecar names its original: `original`, or beside the envelope in format 21 and under.
#[derive(Deserialize)]
struct Identity {
    #[serde(default)]
    original: Option<Value>,
    #[serde(rename = "originalPrint", default)]
    print: Option<Value>,
    #[serde(rename = "originalTail", default)]
    tail: Option<Value>,
}

/// The original a sidecar's `bytes` name, in either shape a version wrote it; `None` when they name none.
pub(crate) fn original_in(bytes: &[u8]) -> Option<Original> {
    let found: Identity = serde_json::from_slice(bytes).ok()?;
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_owned);
    match &found.original {
        Some(o) => Some(Original { print: text(o.get("print"))?, tail: text(o.get("tail")) }),
        None => Some(Original { print: text(found.print.as_ref())?, tail: text(found.tail.as_ref()) }),
    }
}

/// Whether the sidecar `bytes` were written for another file than `original`; its print is read only
/// when they name one.
pub(crate) fn foreign_bytes(bytes: &[u8], original: &Path) -> bool {
    original_in(bytes).is_some_and(|stored| foreign(&stored, of(original).as_deref(), || tail(original)))
}

/// `foreign_bytes` against a print and a tail already read.
pub(crate) fn foreign_with(bytes: &[u8], now: Option<&str>, tail: impl FnOnce() -> Option<String>) -> bool {
    original_in(bytes).is_some_and(|stored| foreign(&stored, now, tail))
}

/// `original`'s print, the one a write stores. Reads three blocks of the file.
pub fn of(original: &Path) -> Option<String> {
    print(original).map(|(text, _)| text)
}

/// Byte values a last block must hold to tell one photo: a scan's clipped or black bottom rows end
/// many files alike, and name no photo.
const TELLING: usize = 64;

/// The digest of `original`'s last block, which a write stores beside its print; none for a block
/// too uniform to tell a photo (`TELLING`). Reads one block.
pub fn tail(original: &Path) -> Option<String> {
    let metadata = stat(original)?;
    let at = seen(&metadata);
    if let Some(tail) = kept(original, at).tail {
        return tail;
    }
    let _wait = crate::waits::wait("identity::tail");
    let mut file = File::open(original).ok()?;
    file.seek(SeekFrom::Start(metadata.len().saturating_sub(BLOCK as u64))).ok()?;
    let mut data = Vec::with_capacity(BLOCK);
    file.take(BLOCK as u64).read_to_end(&mut data).ok()?;
    let mut seen = [false; 256];
    data.iter().for_each(|b| seen[*b as usize] = true);
    let tail = if seen.iter().filter(|s| **s).count() < TELLING { None } else { Some(digest_at(original, metadata.len() as i64, &[1.0])?) };
    keep(original, at, |k| k.tail = Some(tail.clone()));
    tail
}

/// What a photo with no sidecar says: no medal, no roll, not in the ONI Trash.
pub fn blank() -> Envelope {
    Envelope {
        imported_at: None,
        label: Medal::None,
        trashed_at: None,
        film: None,
        manual_order: None,
        mode: ConversionMode::default(),
        pass_of: None,
        leads_passes: false,
        sheet: false,
        exif: super::ExifLine::default(),
        format: None,
        roll_reference: None,
    }
}

/// `document::envelope` for `original`'s sidecar `data`: a foreign one reads blank, as no sidecar does.
/// An earlier format's EXIF line reads as a read gives it, released in memory, so what caches it and an
/// export agree whether the file is brought or not.
pub fn envelope(data: &[u8], original: &Path) -> Option<Envelope> {
    if foreign_bytes(data, original) {
        return Some(served(blank(), original));
    }
    let mut envelope = document::envelope(data)?;
    if matches!(migrate::standing(data), migrate::Standing::Older(_))
        && let Ok((read, _)) = migrate::asked(original, None, |facts| migrate::reading(data, facts, false))
    {
        envelope.exif = read.document.exif_line;
    }
    Some(served(envelope, original))
}

/// `envelope` with what the settings of `original`'s write not yet on disk say, waiting or kept, laid over the file's:
/// what caches the sidecar reads what the app wrote.
pub fn served(envelope: Envelope, original: &Path) -> Envelope {
    let Some(settings) = super::pending::served(original) else { return envelope };
    let Some(laid) = document::encode(&Document::of(settings)).ok().and_then(|bytes| document::envelope(&bytes)) else { return envelope };
    Envelope {
        film: laid.film,
        manual_order: laid.manual_order,
        mode: laid.mode,
        pass_of: laid.pass_of,
        leads_passes: laid.leads_passes,
        sheet: laid.sheet,
        format: laid.format,
        roll_reference: laid.roll_reference,
        ..envelope
    }
}

/// A foreign sidecar moved aside, never lost: `X.NEF (orphan).json`, which no survey reads as a
/// sidecar since `X.NEF (orphan)` is no image's name; numbered when taken.
pub(super) fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = name.strip_suffix(".json").unwrap_or(&name);
    for rank in 1..1000 {
        let tail = if rank == 1 { " (orphan).json".to_owned() } else { format!(" (orphan {rank}).json") };
        // A name past every file system's 255 keeps its tail and as much of its head as fits.
        let mut head: String = stem.to_owned();
        while head.chars().count() + tail.chars().count() > 255 {
            head.pop();
        }
        let target = folder.join(format!("{head}{tail}"));
        match std::fs::symlink_metadata(&target) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                std::fs::rename(path, &target)?;
                return Ok(target);
            }
            Err(e) => return Err(e),
            Ok(_) => {}
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free name for the orphan sidecar"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waits::{self, Mode};

    #[test]
    fn a_print_read_once_is_read_again_only_once_its_file_changes() {
        let dir = std::env::temp_dir().join(format!("oni-identity-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let photo = dir.join("A.NEF");
        std::fs::write(&photo, (0..65_536u32).map(|i| (i * 7 % 251) as u8).collect::<Vec<u8>>()).unwrap();
        waits::mark(Mode::Count);
        let reads = || waits::hits().iter().filter(|h| h.wait == "identity::print").map(|h| h.count).sum::<usize>();
        let first = print(&photo);
        assert_eq!((print(&photo), reads()), (first.clone(), 1), "the second ask takes the print kept");
        // Twin: another file written at the path is read again.
        std::fs::write(&photo, (0..70_000u32).map(|i| (i * 13 % 241) as u8).collect::<Vec<u8>>()).unwrap();
        assert_ne!(print(&photo), first);
        assert_eq!(reads(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
