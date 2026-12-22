//! The sidecar: one JSON per photo, next to the original, and the only source of truth. It reads
//! and edits by hand, and survives a folder move because it travels with the original.

use crate::document::{self, AutoBalance, AutoWhite, Document, Failure, Original, Version};
use crate::date::Date;
use crate::migrate::{self, Refusal, Standing};
use crate::modes::{ConversionMode, Medal};
use crate::settings::PipelineSettings;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

pub(crate) use crate::atomic::write_atomically;
use std::time::{Duration, SystemTime};

mod exif_line;
mod fields;
pub mod held;
pub mod identity;
pub mod pending;
mod said;
pub mod writer;

pub use exif_line::{ExifLine, ExifMetadata, LensSpecification};
pub use fields::{auto_balance, auto_white, set_auto_balance, set_auto_white, set_exif, set_label, set_trashed, update};

/// Delay after the last slider movement, coalescing writes instead of one per frame.
pub const WRITE_DELAY: Duration = Duration::from_millis(400);

/// The suffix goes after the extension, so two originals sharing a base name never share a sidecar; an original kept
/// apart has its sidecar in the folder that keeps it, named by its whole path.
pub fn url_for(original: &Path) -> PathBuf {
    if let Some(dir) = APART.read().unwrap_or_else(|e| e.into_inner()).get(original) {
        return kept_in(dir, original);
    }
    let mut path = original.as_os_str().to_owned();
    path.push(".json");
    PathBuf::from(path)
}

/// The sidecar `dir` keeps of `original`, named by its whole path.
fn kept_in(dir: &Path, original: &Path) -> PathBuf {
    let hash = original.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    let name = original.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    dir.join(format!("{hash:016x}-{name}.json"))
}

/// Each original kept apart and the folder of the app's own holding its sidecar: photos opened one at a time from
/// places the app keeps nothing in.
static APART: std::sync::RwLock<std::collections::BTreeMap<PathBuf, PathBuf>> = std::sync::RwLock::new(std::collections::BTreeMap::new());

/// `originals` keep their sidecars in `dir` from now on.
pub fn keep_apart(dir: &Path, originals: impl IntoIterator<Item = PathBuf>) {
    let mut apart = APART.write().unwrap_or_else(|e| e.into_inner());
    apart.extend(originals.into_iter().map(|o| (o, dir.to_path_buf())));
}

/// `originals` keep their sidecars beside them again, as a roll's photos do, whatever folder kept them apart.
pub fn keep_beside<'a>(originals: impl IntoIterator<Item = &'a Path>) {
    let mut apart = APART.write().unwrap_or_else(|e| e.into_inner());
    originals.into_iter().for_each(|o| _ = apart.remove(o));
}

/// What a read learns about a photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub settings: PipelineSettings,
    /// False for a sidecar from a newer format, or one of an earlier format kept as it is
    /// (`held_back`): the photo opens read-only, never rewritten.
    pub writable: bool,
    pub is_new: bool,
    pub imported_at: Option<Date>,
    pub label: Medal,
    pub exif: ExifLine,
    pub trashed_at: Option<Date>,
    pub auto_balance: Option<AutoBalance>,
    pub auto_white: Option<AutoWhite>,
    pub versions: Vec<Version>,
    /// Why a sidecar of an earlier format could not be brought to this one; shown in memory meanwhile.
    pub held_back: Option<Refusal>,
    /// The sidecar beside it was written for another file of that name: read as none, and set aside
    /// at the first write.
    pub foreign: bool,
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Codec(Failure),
    /// The original is not on disk, its disk away or the file moved: nothing is written beside nothing.
    Unreachable,
    /// The sidecar on disk is from a newer format, which this version never rewrites.
    Newer,
    /// The sidecar on disk is of an earlier format that could not be brought to this one.
    Held(Refusal),
    /// The photo's name and `.json` pass the 255 characters a file system allows a name.
    TooLong,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Codec(e) => write!(f, "{e}"),
            Error::Unreachable => f.write_str("The original cannot be found; its disk may be disconnected. Nothing was saved."),
            Error::Newer => f.write_str("A newer version of ONI wrote these settings, and this one never rewrites them."),
            Error::Held(why) => write!(f, "These settings are in an earlier format and were kept as they are: {why}."),
            Error::TooLong => f.write_str("The photo's name is too long for a settings file beside it. Shorten the name to keep its edits."),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<Failure> for Error {
    fn from(e: Failure) -> Self {
        Error::Codec(e)
    }
}

/// The guard of every write: a sidecar beside a missing original would be adopted by a later namesake.
pub fn original_present(original: &Path) -> Result<(), Error> {
    match original.try_exists() {
        Ok(true) => Ok(()),
        Ok(false) => Err(Error::Unreachable),
        Err(e) => Err(Error::Io(e)),
    }
}

fn fresh(mosaic: bool, foreign: bool) -> Loaded {
    Loaded {
        settings: PipelineSettings::rest(ConversionMode::Negative, mosaic),
        writable: true,
        is_new: true,
        imported_at: None,
        label: Medal::None,
        exif: ExifLine::default(),
        trashed_at: None,
        auto_balance: None,
        auto_white: None,
        versions: Vec::new(),
        held_back: None,
        foreign,
    }
}

/// Reads an original's sidecar (`mosaic`: it decodes through the RAW engine's mosaic), writing nothing:
/// unreadable is an error, never a new photo; an earlier format read-only while a fact it asks is missing.
/// The settings of a write posted and not yet landed are read in place of the disk's.
pub fn read(original: &Path, mosaic: bool) -> Result<Loaded, Error> {
    let _wait = crate::waits::wait("sidecar::read");
    let posted = pending::waiting(original);
    served(read_stored(original, mosaic), original, posted)
}

/// `read` of the sidecar `dir` keeps of `original`, wherever that original keeps its own now: the photo of a roll too
/// reads there what was made of it standing alone.
pub fn read_apart(dir: &Path, original: &Path, mosaic: bool) -> Result<Loaded, Error> {
    let at = kept_in(dir, original);
    if at == url_for(original) {
        return read(original, mosaic);
    }
    let _wait = crate::waits::wait("sidecar::read_apart");
    parsed(stored_at(&at)?, original, mosaic)
}

/// `read` of the disk alone: what a field set keeps around the settings a posted write lays later.
pub(crate) fn read_stored(original: &Path, mosaic: bool) -> Result<Loaded, Error> {
    parsed(stored(original)?, original, mosaic)
}

fn parsed(stored: Option<Vec<u8>>, original: &Path, mosaic: bool) -> Result<Loaded, Error> {
    let Some(bytes) = stored else { return Ok(fresh(mosaic, false)) };
    if identity::foreign_bytes(&bytes, original) {
        return Ok(fresh(mosaic, true));
    }
    standing(&bytes, original, mosaic)
}

/// `read` for an original whose `print` is already known, as the library's index holds it: the original
/// itself is opened only where that print and the sidecar's name two photos.
pub fn read_printed(original: &Path, mosaic: bool, print: &str) -> Result<Loaded, Error> {
    let _wait = crate::waits::wait("sidecar::read_printed");
    let posted = pending::waiting(original);
    let read = match stored(original) {
        Ok(None) => Ok(fresh(mosaic, false)),
        Ok(Some(bytes)) if identity::foreign_with(&bytes, Some(print), || identity::tail(original)) => Ok(fresh(mosaic, true)),
        Ok(Some(bytes)) => standing(&bytes, original, mosaic),
        Err(e) => Err(e),
    };
    served(read, original, posted)
}

/// `read` with the settings of `original`'s write not yet on disk, waiting or kept, which it lays: the app reads
/// what it wrote, whenever its disk takes it. A write landing during the read leaves its slot unseen: `posted` holds it.
fn served(read: Result<Loaded, Error>, original: &Path, posted: Option<writer::Snapshot>) -> Result<Loaded, Error> {
    laid(read, pending::waiting(original).or(posted))
}

/// `served` for the file `now` describes, from memory alone: a read made off the interface thread takes there the
/// writes posted since.
pub fn served_as(read: Result<Loaded, Error>, original: &Path, now: Option<writer::Stamp>) -> Result<Loaded, Error> {
    laid(read, pending::waiting_as(original, now))
}

fn laid(read: Result<Loaded, Error>, written: Option<writer::Snapshot>) -> Result<Loaded, Error> {
    let Some(written) = written else { return read };
    let mut loaded = read?;
    let settings = written.settings;
    loaded.is_new &= settings == PipelineSettings::rest(ConversionMode::Negative, settings.decoded_from_mosaic);
    loaded.settings = settings;
    if let Some(versions) = written.versions {
        loaded.versions = versions;
    }
    loaded.foreign = false;
    Ok(loaded)
}

/// A sidecar's `bytes` read, written for this original.
fn standing(bytes: &[u8], original: &Path, mosaic: bool) -> Result<Loaded, Error> {
    match migrate::standing(bytes) {
        Standing::Current => Ok(Loaded::of(document::decode(bytes)?, true, None)),
        Standing::NotASidecar => Err(Error::Codec(Failure::NotAnObject)),
        Standing::Newer(_) => {
            let (mut c, _) = migrate::asked(original, Some(mosaic), |facts| migrate::reading(bytes, facts, true)).map_err(refused)?;
            c.document.settings = migrate::measured_dyes::marked(c.from, std::mem::take(&mut c.document.settings), original);
            Ok(Loaded::of(c.document, false, None))
        }
        Standing::Older(_) => {
            let (mut c, missing) = migrate::asked(original, Some(mosaic), |facts| migrate::reading(bytes, facts, false)).map_err(refused)?;
            c.document.settings = migrate::measured_dyes::marked(c.from, std::mem::take(&mut c.document.settings), original);
            Ok(Loaded::of(c.document, missing.is_none(), missing))
        }
    }
}

fn refused(why: Refusal) -> Error {
    match why {
        Refusal::Unreadable(e) => Error::Codec(e),
        Refusal::Newer(_) => Error::Newer,
        other => Error::Held(other),
    }
}

/// The sidecar's bytes, `None` when absent; a name too long for the file system names none.
fn stored(original: &Path) -> Result<Option<Vec<u8>>, Error> {
    stored_at(&url_for(original))
}

fn stored_at(sidecar: &Path) -> Result<Option<Vec<u8>>, Error> {
    crate::atomic::drive_held();
    match std::fs::read(sidecar) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::InvalidFilename) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Loaded {
    /// A document as a read gives it.
    pub fn of(document: Document, writable: bool, held_back: Option<Refusal>) -> Loaded {
        Loaded {
            writable: writable && document.version <= document::VERSION,
            is_new: false,
            settings: document.settings.on_offered_film(),
            imported_at: document.imported_at,
            label: document.label,
            exif: document.exif_line,
            trashed_at: document.trashed_at,
            auto_balance: document.auto_balance,
            auto_white: document.auto_white,
            versions: document.versions.into_iter().map(|v| Version { settings: v.settings.on_offered_film(), ..v }).collect(),
            held_back,
            foreign: false,
        }
    }

    /// Writable, or the reason it is not.
    pub fn standing(&self) -> Result<(), Error> {
        match (&self.held_back, self.writable) {
            (_, true) => Ok(()),
            (Some(why), false) => Err(Error::Held(why.clone())),
            (None, false) => Err(Error::Newer),
        }
    }
}

/// What a write sets around the settings; `None` keeps what the file already says.
#[derive(Debug, Clone, Default)]
pub struct WriteOptions {
    pub imported_at: Option<Date>,
    pub label: Option<Medal>,
    pub exif: Option<ExifLine>,
    /// `Some(None)` clears the ONI Trash mark.
    pub trashed_at: Option<Option<Date>>,
    /// `Some(None)` drops a balance kept.
    pub auto_balance: Option<Option<AutoBalance>>,
    pub auto_white: Option<AutoWhite>,
    pub versions: Option<Vec<Version>>,
    /// Keeps the modification date, so the thumbnail key holds.
    pub preserving_revision: bool,
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn restore_modified(path: &Path, time: Option<SystemTime>) {
    if let Some(time) = time
        && let Ok(file) = std::fs::OpenOptions::new().write(true).open(path)
    {
        let _ = file.set_modified(time);
    }
}

/// Writes the sidecar atomically, reading back what the caller left out; never beside a missing original, nor over a
/// newer, unreadable or held-back sidecar. A write posted for the same sidecar lands first, so this one lies over it.
pub fn write(settings: &PipelineSettings, original: &Path, options: WriteOptions) -> Result<(), Error> {
    let _wait = crate::waits::wait("sidecar::write");
    pending::settle(&[original]);
    laid_now(settings, original, options)
}

/// `write` through the writers' one landing, no write of the sidecar on its way; edits a refused write kept go with it, as
/// its maker read them in the settings it lays, and the versions it kept unless `options` names others.
fn laid_now(settings: &PipelineSettings, original: &Path, options: WriteOptions) -> Result<(), Error> {
    let mut snapshot = writer::Snapshot::new(original.to_path_buf(), settings.clone()).preserving(options.preserving_revision);
    snapshot.versions = options.versions.clone().or_else(|| pending::waiting(original).and_then(|kept| kept.versions));
    writer::lay(&snapshot, options, true)?;
    pending::written(&snapshot);
    Ok(())
}

/// The bytes of a sidecar laid, the sidecar held: a landing's settings, or a field set's around the settings a read gives,
/// which it leaves as every read gives them.
pub(crate) fn write_bytes(settings: &PipelineSettings, original: &Path, options: WriteOptions) -> Result<(), Error> {
    original_present(original)?;
    let path = url_for(original);
    if path.file_name().is_some_and(|n| n.to_string_lossy().chars().count() > 255) {
        return Err(Error::TooLong);
    }
    let (print, tail) = (identity::of(original), identity::tail(original));
    let mut bytes = stored(original)?;
    // Another file's settings are kept aside whole, never written over nor taken for this one's.
    let aside = bytes.as_ref().is_some_and(|b| identity::foreign_with(b, print.as_deref(), || tail.clone()));
    if aside {
        identity::set_aside(&path)?;
        bytes = None;
    }
    // A write brings an earlier file to this format first, its roll draft kept in its folder's file;
    // the settings it lays are its own, so a camera matrix it cannot learn holds nothing back.
    let mut whole = false;
    if let Some(b) = bytes.clone().filter(|b| matches!(migrate::standing(b), Standing::Older(_))) {
        match migrate::file(original, Some(settings.decoded_from_mosaic)) {
            Ok(_) => bytes = stored(original)?,
            Err(Refusal::MatrixUnknown | Refusal::CameraUnknown) => {
                migrate::draft::kept_from(original, &b).map_err(|e| Error::Held(Refusal::Drafts(e.to_string())))?;
                whole = true;
            }
            Err(why) => return Err(refused(why)),
        }
    }
    let prior = if options.preserving_revision && !aside { modified(&path) } else { None };
    let existing = match &bytes {
        Some(b) => {
            let loaded = standing(b, original, settings.decoded_from_mosaic)?;
            if !whole {
                loaded.standing()?;
            }
            Some(loaded)
        }
        None => None,
    };
    let existing = existing.as_ref();
    let document = Document {
        original: match print {
            Some(print) => Some(Original { print, tail }),
            None => bytes.as_deref().and_then(identity::original_in),
        },
        imported_at: options.imported_at.or(existing.and_then(|e| e.imported_at)),
        label: options.label.or(existing.map(|e| e.label)).unwrap_or_default(),
        trashed_at: options.trashed_at.unwrap_or_else(|| existing.and_then(|e| e.trashed_at)),
        exif_line: options.exif.or_else(|| existing.map(|e| e.exif.clone())).unwrap_or_default(),
        auto_balance: options.auto_balance.unwrap_or_else(|| existing.and_then(|e| e.auto_balance.clone())),
        auto_white: options.auto_white.or_else(|| existing.and_then(|e| e.auto_white.clone())),
        versions: options.versions.unwrap_or_else(|| existing.map(|e| e.versions.clone()).unwrap_or_default()),
        ..Document::of(settings.clone())
    };
    write_atomically(&path, &document::encode(&document)?)?;
    restore_modified(&path, prior);
    Ok(())
}

/// Deletes only the sidecar, never the original beside it; an absent sidecar is not an error.
pub fn remove(original: &Path) -> io::Result<()> {
    let sidecar = url_for(original);
    match std::fs::remove_file(&sidecar) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Seeds no neutral sidecar beside an untouched photo, but writes a return to neutral over one.
pub fn should_write(settings: &PipelineSettings, original: &Path) -> bool {
    *settings != PipelineSettings::rest(ConversionMode::Negative, settings.decoded_from_mosaic)
        || url_for(original).exists()
}

/// Writes when there is something to write; the message of a failure, `None` otherwise.
pub fn flush(settings: &PipelineSettings, original: Option<&Path>, persisted: Option<&PipelineSettings>, writable: bool) -> Option<String> {
    let original = original?;
    if !writable || Some(settings) == persisted {
        return None;
    }
    let _wait = crate::waits::wait("sidecar::flush");
    if !should_write(settings, original) {
        return None;
    }
    write(settings, original, WriteOptions::default()).err().map(|e| e.to_string())
}

#[cfg(test)]
mod apart_tests {
    use super::*;

    /// An original kept apart has its sidecar in the keeping folder, two of the same name apart; any other stays beside
    /// its photo.
    #[test]
    fn an_original_kept_apart_has_its_sidecar_in_the_keeping_folder() {
        let dir = Path::new("/kept/photos");
        let (a, b) = (PathBuf::from("/dcim/one/IMG_1.jpg"), PathBuf::from("/dcim/two/IMG_1.jpg"));
        keep_apart(dir, [a.clone(), b.clone()]);
        let (sa, sb) = (url_for(&a), url_for(&b));
        assert!(sa.starts_with(dir) && sb.starts_with(dir) && sa != sb, "{sa:?} {sb:?}");
        assert!(sa.file_name().unwrap().to_string_lossy().ends_with("-IMG_1.jpg.json"));
        // Twin: an original not kept apart keeps its sidecar beside it.
        assert_eq!(url_for(Path::new("/dcim/three/IMG_2.jpg")), PathBuf::from("/dcim/three/IMG_2.jpg.json"));
    }
}
