//! What the Swift app keeps in `UserDefaults`, kept in one JSON file of the support folder under the
//! same keys, so a value read at launch is the one written by the last session.

use oni_core::auto::Modes;
use oni_core::balance::Auto;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// The folder the archive showed when the app last opened one.
pub const OPENED_FOLDER: &str = "openedFolder";
/// `@AppStorage("galleryColumns")`: the gallery's tile size, a rung of its ladder.
pub const GALLERY_COLUMNS: &str = "galleryColumns";
/// `@AppStorage("soundMuted")`: the key clicks silenced; unset reads as silenced, the owner's default.
pub const SOUND_MUTED: &str = "soundMuted";
/// `@AppStorage("correctionBrushRadius")`: the De-dust brush's radius, kept across photos and launches.
pub const BRUSH_RADIUS: &str = "correctionBrushRadius";
/// Beyond Swift: auto De-dust's Sensitivity, 0 to 1.
pub const DUST_SENSITIVITY: &str = "autoDustSensitivity";
/// The Scratches tool's Sensitivity, 0 to 1, kept across photos and launches.
pub const SCRATCH_SENSITIVITY: &str = "scratchSensitivity";
/// The RAW decoded whole as a photo opens, a choice this build adds; off, LibRaw's half size, 3 to 5
/// times faster, and the editor reads it at every zoom.
pub const FULL_DECODE: &str = "fullDecode";
/// The zoom kept from one photo to the next, a choice this build adds; each opens fitted without it.
pub const KEEP_ZOOM: &str = "keepZoom";
/// The Zone System's overlay on the editor's photo.
pub const ZONES: &str = "zoneSystem";
/// The language the app speaks, `en`, `fr` or `es`, a choice this build adds; the system's without it.
pub const LANGUAGE: &str = "language";
/// The look's rows the last Copy Settings carried, which the next one opens on; the look whole without it.
pub const COPY_CARRIES: &str = "copyCarries";
/// Prepare the Roll ends on every frame together, a choice this build adds; without it, on the roll's first frame alone.
pub const WHOLE_ROLL_AFTER_PREPARE: &str = "wholeRollAfterPrepare";
/// Colour's filters read as an enlarger's C, M and Y, a choice this build adds; Temperature and Tint without it.
pub const FILTRATION_CMY: &str = "filtrationCmy";
/// Auto White Point laid on every photo at the end of Prepare the Roll; on in a file written without the key.
pub const AUTO_WHITE_POINT: &str = "autoWhitePoint";
/// The Auto White Balance choice a photo never balanced opens on, under the name a sidecar keeps it by;
/// `DEFAULT_BALANCE` without it, none on `off`.
pub const AUTO_BALANCE: &str = "autoBalance";
/// The balance a photo never balanced opens on until Settings choose another or turn it off.
pub const DEFAULT_BALANCE: Auto = Auto::Soft;
/// What `AUTO_BALANCE` holds once Settings turns the automatic balance off.
pub const BALANCE_OFF: &str = "off";
/// The export's notice keeps its invitation to share off for good, until Settings brings it back.
pub const EXPORT_INVITE_HIDDEN: &str = "exportInviteHidden";

enum Read {
    Absent,
    Parsed(Map<String, Value>),
    Unreadable,
}

pub struct Preferences {
    file: PathBuf,
    values: Map<String, Value>,
}

impl Preferences {
    pub fn file_path(support: &Path) -> PathBuf {
        support.join("preferences.json")
    }

    /// The support folder's preferences; a missing or unreadable file reads as none set.
    pub fn load(support: &Path) -> Preferences {
        let file = Self::file_path(support);
        let values = match Self::read(&file) {
            Ok(Read::Parsed(values)) => values,
            _ => Map::new(),
        };
        Preferences { file, values }
    }

    /// The file as it stands; an error when the disk refuses to read it.
    fn read(file: &Path) -> std::io::Result<Read> {
        match std::fs::read(file) {
            Ok(data) => Ok(match serde_json::from_slice::<Value>(&data) {
                Ok(Value::Object(values)) => Read::Parsed(values),
                _ => Read::Unreadable,
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Read::Absent),
            Err(e) => Err(e),
        }
    }

    pub fn string(&self, key: &str) -> Option<&str> {
        self.values.get(key)?.as_str()
    }

    pub fn value(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        self.values.get(key)?.as_bool()
    }

    pub fn int(&self, key: &str) -> Option<i64> {
        self.values.get(key)?.as_i64()
    }

    /// Whether Colour shows its filters as C, M and Y; Temperature and Tint in a file written without the key.
    pub fn filtration_cmy(&self) -> bool {
        self.bool(FILTRATION_CMY).unwrap_or(false)
    }

    /// Whether Prepare the Roll ends on the whole roll together; off in a file written without the key.
    pub fn whole_roll_after_prepare(&self) -> bool {
        self.bool(WHOLE_ROLL_AFTER_PREPARE).unwrap_or(false)
    }

    /// The automatic modes: Auto White Point at each Prepare the Roll unless turned off, and the balance each photo opens
    /// on, `DEFAULT_BALANCE` until Settings chooses another or turns it off; a name no build wrote reads as the default.
    pub fn auto_modes(&self) -> Modes {
        let balance = match self.value(AUTO_BALANCE) {
            Some(Value::String(name)) if name == BALANCE_OFF => None,
            Some(k) => Some(serde_json::from_value::<Auto>(k.clone()).unwrap_or(DEFAULT_BALANCE)),
            None => Some(DEFAULT_BALANCE),
        };
        Modes { white: self.bool(AUTO_WHITE_POINT).unwrap_or(true), balance }
    }

    pub fn export_invite(&self) -> bool {
        !self.bool(EXPORT_INVITE_HIDDEN).unwrap_or(false)
    }

    /// The whole file written at once, read again first as another holder may have written a key;
    /// a failure is also logged, as most callers have nothing better to do with it.
    pub fn set(&mut self, key: &str, value: Value) -> std::io::Result<()> {
        let written = self.write(key, value);
        if let Err(e) = &written {
            crate::timing::line(&format!("the preference {key} could not be kept: {e}"));
        }
        written
    }

    /// A file that does not parse is set aside whole and the keys this holder knows go on; one the
    /// disk refuses to read is never replaced.
    fn write(&mut self, key: &str, value: Value) -> std::io::Result<()> {
        // One write at a time in the process, so a holder on another thread never loses this one's key.
        static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _turn = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let mut values = match Self::read(&self.file)? {
            Read::Parsed(values) => values,
            Read::Unreadable => {
                oni_library::set_aside(&self.file)?;
                self.values.clone()
            }
            Read::Absent => Map::new(),
        };
        values.insert(key.to_owned(), value);
        self.values = values;
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let text = serde_json::to_vec_pretty(&self.values).map_err(std::io::Error::other)?;
        oni_settings::atomic::write_atomically(&self.file, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_written_is_read_back_by_the_next_session() {
        let dir = std::env::temp_dir().join(format!("oni-app-preferences-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut first = Preferences::load(&dir);
        assert_eq!(first.string(OPENED_FOLDER), None, "a fresh support folder names no folder");
        first.set(OPENED_FOLDER, Value::from("/Volumes/Scans/Roll 12")).unwrap();
        first.set("soundMuted", Value::from(true)).unwrap();
        let next = Preferences::load(&dir);
        assert_eq!(next.string(OPENED_FOLDER), Some("/Volumes/Scans/Roll 12"));
        assert_eq!(next.bool("soundMuted"), Some(true));
        // A holder loaded before another wrote keeps that key when it writes its own.
        let mut early = Preferences::load(&dir);
        Preferences::load(&dir).set("navigatorBase", Value::from("/Volumes/T7")).unwrap();
        early.set(OPENED_FOLDER, Value::from("/Volumes/Scans/Roll 13")).unwrap();
        assert_eq!(Preferences::load(&dir).string("navigatorBase"), Some("/Volumes/T7"));
        // Twin: the key the early holder wrote is the one read back.
        assert_eq!(Preferences::load(&dir).string(OPENED_FOLDER), Some("/Volumes/Scans/Roll 13"));
        // Twin: a torn file reads as nothing set rather than failing the launch.
        std::fs::write(Preferences::file_path(&dir), b"{\"openedFolder\": ").unwrap();
        assert_eq!(Preferences::load(&dir).string(OPENED_FOLDER), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn set_aside(dir: &Path) -> Vec<Vec<u8>> {
        let mut found: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
        found.retain(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("preferences.json.unreadable-")));
        found.iter().map(|p| std::fs::read(p).unwrap()).collect()
    }

    #[test]
    fn a_damaged_preferences_file_is_kept_aside_not_lost() {
        let dir = std::env::temp_dir().join(format!("oni-app-preferences-damaged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut holder = Preferences::load(&dir);
        holder.set(OPENED_FOLDER, Value::from("/Volumes/Scans/Roll 12")).unwrap();
        holder.set(LANGUAGE, Value::from("fr")).unwrap();
        let torn = b"{\"openedFolder\": \"/Volumes/Sca";
        std::fs::write(Preferences::file_path(&dir), torn).unwrap();
        holder.set(GALLERY_COLUMNS, Value::from(5)).unwrap();
        assert_eq!(set_aside(&dir), [torn.to_vec()], "the torn bytes are kept beside, whole");
        let next = Preferences::load(&dir);
        assert_eq!(next.string(OPENED_FOLDER), Some("/Volumes/Scans/Roll 12"), "a key the holder knew goes on");
        assert_eq!((next.string(LANGUAGE), next.int(GALLERY_COLUMNS)), (Some("fr"), Some(5)));
        // Twin: a file that reads is never set aside.
        Preferences::load(&dir).set(KEEP_ZOOM, Value::from(true)).unwrap();
        assert_eq!(set_aside(&dir).len(), 1);
        // Twin: a file the disk refuses to read is never replaced.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file = Preferences::file_path(&dir);
            let before = std::fs::read(&file).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
            let refused = Preferences::load(&dir).set(KEEP_ZOOM, Value::from(false));
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert!(refused.is_err());
            assert_eq!(std::fs::read(&file).unwrap(), before);
        }
        let leftovers = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).count();
        assert_eq!(leftovers, 0, "no temporary is left beside");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 1.5.6's reading of the file (eac39604, `Preferences::read`): a JSON object, else set aside unread.
    fn read_by_1_5_6(file: &Path) -> Option<Map<String, Value>> {
        match serde_json::from_slice::<Value>(&std::fs::read(file).ok()?) {
            Ok(Value::Object(values)) => Some(values),
            _ => None,
        }
    }

    /// 1.5.6's write of one of its keys: the file read again, the key laid in, every other key kept.
    fn written_by_1_5_6(file: &Path, key: &str, value: Value) {
        let mut values = read_by_1_5_6(file).expect("1.5.6 reads the file before its write");
        values.insert(key.to_owned(), value);
        std::fs::write(file, serde_json::to_vec_pretty(&values).unwrap()).unwrap();
    }

    #[test]
    fn auto_white_point_and_auto_soft_until_settings_choose_otherwise() {
        let dir = std::env::temp_dir().join(format!("oni-app-preferences-auto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Preferences::load(&dir).auto_modes(), Modes { white: true, balance: Some(Auto::Soft) }, "without its keys");
        let mut p = Preferences::load(&dir);
        p.set(AUTO_WHITE_POINT, false.into()).unwrap();
        p.set(AUTO_BALANCE, "cold".into()).unwrap();
        assert_eq!(Preferences::load(&dir).auto_modes(), Modes { white: false, balance: Some(Auto::Cold) });
        // Twins: every choice reads back as itself under the name Settings writes, Natural's as Soft, Off as none, and a
        // name no build wrote as the default.
        for auto in Auto::ALL {
            p.set(AUTO_BALANCE, serde_json::to_value(auto).unwrap()).unwrap();
            assert_eq!(Preferences::load(&dir).auto_modes().balance, Some(auto));
        }
        // Natural reads as Soft by its own name, not as the default a name no build wrote falls back on.
        assert_eq!(serde_json::from_value::<Auto>("natural".into()).ok(), Some(Auto::Soft));
        p.set(AUTO_BALANCE, "natural".into()).unwrap();
        assert_eq!(Preferences::load(&dir).auto_modes().balance, Some(Auto::Soft));
        p.set(AUTO_BALANCE, BALANCE_OFF.into()).unwrap();
        assert_eq!(Preferences::load(&dir).auto_modes().balance, None);
        p.set(AUTO_BALANCE, "sepia".into()).unwrap();
        assert_eq!(Preferences::load(&dir).auto_modes().balance, Some(Auto::Soft));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_whole_roll_choice_reads_off_without_its_key_and_rides_through_1_5_6() {
        let dir = std::env::temp_dir().join(format!("oni-app-preferences-whole-roll-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = Preferences::file_path(&dir);
        // The file as 1.5.6 leaves it: its own keys, none of this choice.
        std::fs::write(&file, br#"{ "keepZoom": true, "language": "fr", "soundMuted": false }"#).unwrap();
        assert!(!Preferences::load(&dir).whole_roll_after_prepare(), "without its key, Prepare ends on one frame");
        Preferences::load(&dir).set(WHOLE_ROLL_AFTER_PREPARE, Value::from(true)).unwrap();
        assert!(Preferences::load(&dir).whole_roll_after_prepare(), "twin: the key written reads on");
        let shipped = read_by_1_5_6(&file).expect("1.5.6 parses the file this build writes");
        assert_eq!((shipped.get(KEEP_ZOOM), shipped.get(LANGUAGE)), (Some(&Value::from(true)), Some(&Value::from("fr"))), "1.5.6's keys as it left them");
        // 1.5.6 writing a key of its own keeps the choice, which this build reads again.
        written_by_1_5_6(&file, GALLERY_COLUMNS, Value::from(6));
        assert!(Preferences::load(&dir).whole_roll_after_prepare(), "the choice outlives a 1.5.6 write");
        assert_eq!(Preferences::load(&dir).int(GALLERY_COLUMNS), Some(6));
        // Twin: a file that is no JSON object is one 1.5.6 sets aside, which the check above would catch.
        std::fs::write(&file, b"[true]").unwrap();
        assert!(read_by_1_5_6(&file).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
