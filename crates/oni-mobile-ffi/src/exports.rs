//! The phone's own record of a roll's exports, beside no sidecar: each file written with the look it was rendered on,
//! and each frame's look as Prepare wrote it, so the strip says which photos were edited, exported or changed since.

use crate::roll::{current, name_of};
use oni_settings::PipelineSettings;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// Bumped whenever a negative's same settings export other pixels, so every file written before reads as changed since;
/// a digital photo's is its films' own.
pub(crate) const RENDER_GENERATION: u32 = 1;

/// A file an export wrote for a photo: the look it rendered, its format, where it lies, and its length and change time
/// then, which any other write of it moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Written {
    look: u64,
    jpeg: bool,
    file: String,
    length: u64,
    modified: u64,
}

/// The photo a file was written from: its name in the roll and the print of its own file, which another photo put under
/// that name does not have.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Source {
    photo: String,
    print: String,
}

impl Source {
    /// The photo at `path`; none for a file unread.
    pub fn of(path: &str) -> Option<Source> {
        Some(Source { photo: name_of(path), print: oni_settings::sidecar::identity::of(Path::new(path))? })
    }

    /// The contact sheet of the roll whose first photo is at `first`.
    pub fn sheet(first: &str) -> Option<Source> {
        Some(Source { photo: String::new(), ..Source::of(first)? })
    }
}

/// A roll's record: the time its last file landed, its files by photo name, each frame's look as Prepare wrote it, and
/// those the roll's own steps gave it since, all kept so an undo back to one still reads as no edit.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Record {
    #[serde(default)]
    at: i64,
    #[serde(default)]
    files: BTreeMap<String, Written>,
    /// Each file written, by its path, with the photo it shows: that photo alone writes over it.
    #[serde(default)]
    sources: BTreeMap<String, Source>,
    #[serde(default)]
    prepared: BTreeMap<String, u64>,
    #[serde(default)]
    followed: BTreeMap<String, Vec<u64>>,
    /// Whether the balance laid with no hand asking has been taken off the roll's photos: once a roll, so one chosen since stays.
    #[serde(default)]
    pub unbalanced: bool,
}

/// Where a photo's export stands: never written or its file gone or replaced, written on the look it has now, or on
/// another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Mark {
    None,
    Current,
    Stale,
}

/// A photo of the roll as the strip marks it: edited since Prepare, its export, and that export's format (JPEG or TIFF)
/// while its file stands; `look` names its settings, so a tile drawn on another is drawn again.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct FrameMark {
    pub edited: bool,
    pub export: Mark,
    pub jpeg: Option<bool>,
    pub look: u64,
}

/// The roll's last export: when its last file landed, in milliseconds since 1970, how many photos changed since and how
/// many have a file standing.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct ExportRecord {
    pub at_ms: i64,
    pub changed: u32,
    pub exported: u32,
}

/// FNV-1a on 64 bits: the same bytes give the same name in every build.
pub(crate) fn fnv(bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// What an export renders of `s` in `jpeg`'s format (none: the look alone, as Prepare wrote it), on the sRGB screen:
/// FNV-1a over the settings' JSON, its keys in order, the format, the space and the render's generation.
pub(crate) fn fingerprint(s: &PipelineSettings, jpeg: Option<bool>) -> u64 {
    let json = serde_json::to_value(s).map(|v| v.to_string()).unwrap_or_default();
    let format = match jpeg {
        Some(true) => "jpeg",
        Some(false) => "tiff16",
        None => "",
    };
    // The look alone says what a hand moved, which no render's change touches.
    let generation = if jpeg.is_some() && s.mode.is_digital() { oni_engine::thumbnails::FILMED } else { RENDER_GENERATION };
    let tail = format!("|{format}|srgb|{generation}");
    fnv(json.bytes().chain(tail.bytes()))
}

/// A file's length and change time in nanoseconds, none where it is gone.
fn stamp(file: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(file).ok().filter(|m| m.is_file())?;
    let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos() as u64;
    Some((meta.len(), modified))
}

impl Record {
    /// The record of the roll in `folder`, kept in `support`: one file a roll, named by its folder's path.
    fn path(support: &Path, folder: &Path) -> PathBuf {
        let key = fnv(folder.to_string_lossy().bytes());
        support.join("exports").join(format!("{key:016x}.json"))
    }

    pub fn load(support: &Path, folder: &Path) -> Record {
        std::fs::read(Record::path(support, folder)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// The roll's record moved by `change`, which says whether it did, then written: read again under a lock each time, an
    /// export and the roll's own steps writing it from their own threads.
    pub fn update(support: &Path, folder: &Path, change: impl FnOnce(&mut Record) -> bool) {
        static WRITING: Mutex<()> = Mutex::new(());
        let _held = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
        let mut record = Record::load(support, folder);
        if change(&mut record)
            && let Err(e) = record.save(support, folder)
        {
            oni_engine::timing::line(&format!("the export record is not kept: {e}"));
        }
    }

    /// Written whole through a rename, so a kill mid-write leaves the last record.
    pub fn save(&self, support: &Path, folder: &Path) -> Result<(), String> {
        let path = Record::path(support, folder);
        std::fs::create_dir_all(path.parent().unwrap_or(support)).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        oni_settings::atomic::write_atomically(&path, &bytes).map_err(|e| e.to_string())
    }

    /// `photo`'s file landed at `file`, rendered on `settings` in `jpeg`'s format, at `at` ms.
    pub fn landed(&mut self, photo: &str, file: &Path, settings: &PipelineSettings, jpeg: bool, at: i64) {
        let Some((length, modified)) = stamp(file) else { return };
        let written = Written { look: fingerprint(settings, Some(jpeg)), jpeg, file: file.to_string_lossy().into_owned(), length, modified };
        self.files.insert(name_of(photo), written);
        self.at = at;
    }

    /// `source`'s file is now `file`, the one it had in that folder and format its own no more.
    pub fn named(&mut self, source: Source, file: &Path) {
        let beside = |held: &str| (Path::new(held).parent(), Path::new(held).extension()) == (file.parent(), file.extension());
        self.sources.retain(|held, of| *of != source || !beside(held));
        self.sources.insert(file.to_string_lossy().into_owned(), source);
    }

    /// The file `source` was last written to in `folder` as a `.{extension}`; for a photo, one written before files
    /// named their source stands for it while the photo is the older of the two.
    pub fn file_of(&self, source: &Source, photo: Option<&Path>, folder: &Path, extension: &str) -> Option<PathBuf> {
        let there = |file: &Path| file.parent() == Some(folder) && file.extension().is_some_and(|e| e == extension);
        let named = self.sources.iter().find(|(file, of)| *of == source && there(Path::new(file))).map(|(file, _)| PathBuf::from(file));
        named.or_else(|| {
            let w = self.files.get(&source.photo).filter(|w| !self.sources.contains_key(&w.file) && there(Path::new(&w.file)))?;
            let file = PathBuf::from(&w.file);
            (stamp(&file) == Some((w.length, w.modified)) && stamp(photo?)?.1 <= w.modified).then_some(file)
        })
    }

    /// Each of `photos` as Prepare wrote it, on `settings`.
    pub fn prepared(&mut self, photos: impl IntoIterator<Item = (String, PipelineSettings)>) {
        for (path, s) in photos {
            let name = name_of(&path);
            self.followed.remove(&name);
            self.prepared.insert(name, fingerprint(&s, None));
        }
    }

    /// Whether the phone itself prepared the roll.
    pub fn prepared_here(&self) -> bool {
        !self.prepared.is_empty()
    }

    /// Whether `look` is one no hand gave the photo `name`: Prepare's or a step of its roll's.
    fn untouched(&self, name: &str, look: u64) -> bool {
        self.prepared.get(name) == Some(&look) || self.followed.get(name).is_some_and(|l| l.contains(&look))
    }

    /// An automatic step moved `photo` from `before` to `after`: a photo no hand had moved takes the new look as its own too,
    /// so the step reads as no edit. Whether the record moved with it.
    pub fn followed(&mut self, photo: &str, before: &PipelineSettings, after: &PipelineSettings) -> bool {
        let name = name_of(photo);
        let (was, now) = (fingerprint(before, None), fingerprint(after, None));
        let moved = self.untouched(&name, was) && !self.untouched(&name, now);
        if moved {
            self.followed.entry(name).or_default().push(now);
        }
        moved
    }

    /// `photo` as the strip marks it, on `settings`, what its sidecar holds now.
    pub fn mark(&self, photo: &str, settings: &PipelineSettings) -> FrameMark {
        let name = name_of(photo);
        let look = fingerprint(settings, None);
        let edited = self.prepared.contains_key(&name) && !self.untouched(&name, look);
        let standing = self.files.get(&name).filter(|w| stamp(Path::new(&w.file)) == Some((w.length, w.modified)));
        let export = match standing {
            None => Mark::None,
            Some(w) if w.look == fingerprint(settings, Some(w.jpeg)) => Mark::Current,
            Some(_) => Mark::Stale,
        };
        FrameMark { edited, export, jpeg: standing.map(|w| w.jpeg), look }
    }

    /// The roll's last export as `marks` stand; none before any file was written.
    pub fn summary(&self, marks: &[FrameMark]) -> Option<ExportRecord> {
        let count = |m: Mark| marks.iter().filter(|f| f.export == m).count() as u32;
        (!self.files.is_empty()).then(|| ExportRecord { at_ms: self.at, changed: count(Mark::Stale), exported: count(Mark::Current) + count(Mark::Stale) })
    }
}

/// Milliseconds since 1970.
pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The settings of each of `photos`: those among `held`, else its sidecar's.
pub(crate) fn kept_all(photos: &[String], held: &[(String, PipelineSettings)]) -> Vec<PipelineSettings> {
    oni_engine::across::each(photos, |p| current(p, held))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("oni-exports-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_fingerprint_moves_with_the_look_and_the_format_alone() {
        let s = PipelineSettings::default();
        assert_eq!(fingerprint(&s, Some(true)), fingerprint(&s.clone(), Some(true)), "the same settings, the same print");
        let mut warmer = s.clone();
        warmer.gains.stops[0] += 0.1;
        assert_ne!(fingerprint(&warmer, Some(true)), fingerprint(&s, Some(true)));
        // Twin: the same look in TIFF is another file.
        assert_ne!(fingerprint(&s, Some(false)), fingerprint(&s, Some(true)));
    }

    #[test]
    fn a_file_reads_current_then_stale_then_gone() {
        let (root, support) = (folder("marks"), folder("marks-support"));
        let photo = root.join("A.tif").to_string_lossy().into_owned();
        let file = root.join("exports-A.jpg");
        std::fs::write(&file, b"jpeg").unwrap();
        let s = PipelineSettings::default();
        let look = fingerprint(&s, None);
        let mut record = Record::default();
        record.prepared([(photo.clone(), s.clone())]);
        assert_eq!(record.mark(&photo, &s), FrameMark { edited: false, export: Mark::None, jpeg: None, look });
        record.landed(&photo, &file, &s, true, 42);
        record.save(&support, &root).unwrap();
        let record = Record::load(&support, &root);
        assert_eq!(record.mark(&photo, &s), FrameMark { edited: false, export: Mark::Current, jpeg: Some(true), look });
        let mut edited = s.clone();
        edited.gains.stops[1] += 0.2;
        assert_eq!(record.mark(&photo, &edited), FrameMark { edited: true, export: Mark::Stale, jpeg: Some(true), look: fingerprint(&edited, None) });
        assert_eq!(record.summary(&[record.mark(&photo, &edited)]), Some(ExportRecord { at_ms: 42, changed: 1, exported: 1 }));
        // Twin: the file replaced by another of another length reads as no export.
        std::fs::write(&file, b"another jpeg").unwrap();
        assert_eq!(record.mark(&photo, &s).export, Mark::None);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(record.mark(&photo, &s), FrameMark { edited: false, export: Mark::None, jpeg: None, look });
        let _ = (std::fs::remove_dir_all(&root), std::fs::remove_dir_all(&support));
    }

    #[test]
    fn an_automatic_step_on_an_untouched_photo_is_no_edit() {
        let s = PipelineSettings::default();
        let mut laid = s.clone();
        laid.gains.stops[2] += 0.3;
        let mut record = Record::default();
        record.prepared([("A.tif".to_string(), s.clone())]);
        assert!(record.followed("A.tif", &s, &laid));
        assert!(!record.mark("A.tif", &laid).edited);
        // Taken back by an undo, the photo is still one no hand moved, and prepared again it stands on that look alone.
        assert!(!record.mark("A.tif", &s).edited);
        record.prepared([("A.tif".to_string(), s.clone())]);
        assert!(record.mark("A.tif", &laid).edited);
        // Twin: a photo the hand had moved stays edited through the step.
        let mut hand = s.clone();
        hand.gains.stops[0] += 0.5;
        let mut moved = hand.clone();
        moved.gains.stops[2] += 0.3;
        let mut record = Record::default();
        record.prepared([("A.tif".to_string(), s)]);
        assert!(!record.followed("A.tif", &hand, &moved));
        assert!(record.mark("A.tif", &moved).edited);
    }

    #[test]
    fn a_file_is_found_again_by_its_own_photo_an_earlier_build_s_too() {
        let root = folder("sources");
        let (photo, file) = (root.join("A.tif"), root.join("A 2.jpg"));
        std::fs::write(&photo, b"a photo").unwrap();
        let path = photo.to_string_lossy().into_owned();
        let source = Source::of(&path).expect("a print");
        std::fs::write(&file, b"jpeg").unwrap();
        // As an earlier build kept it: by its photo's name alone.
        let mut record = Record::default();
        record.landed(&path, &file, &PipelineSettings::default(), true, 1);
        assert_eq!(record.file_of(&source, Some(&photo), &root, "jpg"), Some(file.clone()));
        assert_eq!(record.file_of(&source, Some(&photo), &root, "tif"), None, "another format is another file");
        record.named(source.clone(), &file);
        assert_eq!(record.file_of(&source, None, &root, "jpg"), Some(file.clone()));
        // Twin: another photo put under the name since has neither.
        std::fs::write(&photo, b"another").unwrap();
        std::fs::File::options().write(true).open(&photo).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60)).unwrap();
        let other = Source::of(&path).expect("a print");
        assert_eq!(record.file_of(&other, Some(&photo), &root, "jpg"), None);
        record.sources.clear();
        assert_eq!(record.file_of(&other, Some(&photo), &root, "jpg"), None);
        // One name a photo, in one folder and format.
        record.named(source.clone(), &file);
        record.named(source, &root.join("A.jpg"));
        assert_eq!(record.sources.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }
}
