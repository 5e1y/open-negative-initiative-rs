//! The library tree's states: each folder's roll and reach read with its listing off the interface
//! thread, the disks' coming and going, and the folds kept across launches.

use crate::studio::Studio;
use gpui::Context;
use oni_i18n::tr;
use oni_library::navigator::{Computer, Navigation, children};
use oni_library::presence::{self, Away, Presence};
use oni_library::{folders, paths};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

/// The library's heading folded, kept in the preferences.
pub const FOLDED: &str = "navigatorFoldedSections";
/// The rows unfolded, kept in the preferences.
pub const UNFOLDED: &str = "navigatorUnfolded";

/// What a listing found of a folder beyond its folders: the stock of the roll it holds, whether it waits on its Prepare,
/// and its reach.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    pub roll: Option<&'static str>,
    pub unprepared: bool,
    pub presence: Presence,
}

/// A folder listed: its folders, then its own facts. Reads the disk.
pub fn listed(folder: &str) -> (Option<Vec<String>>, Facts) {
    let found = children(folder);
    // The disk's own refusal tells a folder denied from one gone: a folder denied still answers a look at it.
    let refused = found.is_none().then(|| std::fs::read_dir(folder).err()).flatten();
    let presence = refused.map_or(Presence::Present, |e| presence::refused(folder, &e, &Computer::system()));
    let photos = if found.is_some() { crate::library::folder::photos(Path::new(folder)) } else { Vec::new() };
    let roll = (!photos.is_empty()).then(|| oni_engine::library::roll_stock(folders::roll(folder).as_ref(), None));
    (found, Facts { roll, unprepared: unprepared(&photos), presence })
}

/// A roll waits on its Prepare while a photo lies in it out of the ONI Trash and none is prepared. Reads the disk.
fn unprepared(photos: &[String]) -> bool {
    let mut held = false;
    for photo in photos {
        let path = Path::new(photo);
        let read = oni_settings::sidecar::read(path, oni_decode::decodes_via_mosaic(path));
        if read.is_ok_and(|l| l.trashed_at.is_some()) {
            continue;
        }
        if oni_engine::prepare::roll_measure::prepared(photo) {
            return false;
        }
        held = true;
    }
    held
}

/// The walk as the last launch left it: its heading folded or not, its rows unfolded.
pub fn remembered(preferences: &oni_engine::preferences::Preferences) -> Navigation {
    let strings = |key: &str| -> BTreeSet<String> {
        let kept = preferences.value(key).and_then(Value::as_array);
        kept.map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default()
    };
    Navigation::new(strings(FOLDED), strings(UNFOLDED), Vec::new())
}

/// A row's state: its disk away from the path and the volumes mounted, else what its last listing found.
pub fn presence(path: &str, facts: Option<&Facts>, mounted: Option<&[String]>, computer: &Computer) -> Presence {
    let away = computer.is_on_volume(path) && mounted.is_some_and(|m| !m.iter().any(|v| paths::holds(v, path)));
    if away { Presence::Offline(Away::Disconnected) } else { facts.map(|f| f.presence).unwrap_or_default() }
}

/// A row out of reach in words: its caption, then its help; none for one there.
pub fn row_words(presence: Presence, path: &str, computer: &Computer) -> Option<(String, String)> {
    let disk = computer.volume_root(path).map(|r| paths::name(&r)).filter(|n| !n.is_empty());
    let shown = oni_i18n::named(path);
    Some(match presence {
        Presence::Present => return None,
        Presence::Offline(Away::Disconnected) => match disk {
            Some(disk) => (tr!("{disk} not connected", disk = disk), tr!("{path} is on “{disk}”, which is not connected.", path = shown, disk = disk)),
            None => (tr("Not connected").to_string(), tr!("{path} is on a disk that is not connected.", path = shown)),
        },
        Presence::Offline(Away::Denied) => (tr("Access denied").to_string(), tr!("ONI is refused access to {path}.", path = shown)),
        Presence::Missing => (tr("Not found").to_string(), tr!("{path} is no longer there: moved, renamed or deleted outside ONI.", path = shown)),
    })
}

/// Why a folder clicked shows nothing.
pub fn unshown(folder: &Path, computer: &Computer) -> String {
    let path = folder.to_string_lossy();
    let name = oni_i18n::named(&paths::name(&path));
    match presence::of(&path, computer) {
        Presence::Offline(Away::Disconnected) => match computer.volume_root(&path).map(|r| paths::name(&r)) {
            Some(volume) => tr!("“{name}” cannot be shown: its disk “{volume}” is not connected.", name = name, volume = volume),
            None => tr!("{path} is on a disk that is not connected.", path = oni_i18n::named(&path)),
        },
        Presence::Offline(Away::Denied) => tr!("“{name}” cannot be shown: ONI has no access to it.", name = name),
        Presence::Missing => tr!("Not found: {path}", path = oni_i18n::named(&path)),
        Presence::Present => tr("No Photo Recognised").to_string(),
    }
}

impl Studio {
    /// The folds written to the preferences once they moved, so the next launch walks the tree as this one left it.
    pub fn remember_folds(&mut self) {
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        let now = nav.model.remembered();
        if nav.remembered.as_ref() == Some(&now) {
            return;
        }
        let strings = |list: &[String]| Value::Array(list.iter().cloned().map(Value::String).collect());
        let mut preferences = oni_engine::preferences::Preferences::load(&self.support);
        let _ = preferences.set(FOLDED, strings(&now.0));
        let _ = preferences.set(UNFOLDED, strings(&now.1));
        nav.remembered = Some(now);
    }

    /// The disks mounted as read: the rows on them answer again, and the folders the disk refused are listed anew.
    pub fn volumes_read(&mut self, volumes: Vec<String>, cx: &mut Context<Self>) {
        self.gallery.sides.mounted = Some(volumes);
        if let Some(nav) = self.gallery.sides.nav.as_mut() {
            nav.model.retry();
        }
        cx.notify();
    }

    /// The tree's rows with their states, which the checks read.
    pub fn tree_state(&self) -> Value {
        let Some(nav) = self.gallery.sides.nav.as_ref() else { return Value::Null };
        let computer = Computer::system();
        let row = |(path, depth): &(String, usize)| {
            let facts = nav.facts.get(path);
            let caption = row_words(presence(path, facts, self.gallery.sides.mounted.as_deref(), &computer), path, &computer).map(|w| w.0);
            let unprepared = facts.is_some_and(|f| f.unprepared);
            serde_json::json!({ "name": paths::name(path), "depth": depth, "roll": facts.and_then(|f| f.roll), "unprepared": unprepared, "away": caption })
        };
        let rows = nav.rows.iter().filter(|(p, _)| !oni_library::navigator::is_heading(p)).map(row).collect::<Vec<_>>();
        serde_json::json!({ "rows": rows, "folded": nav.model.folded, "unfolded": nav.model.unfolded })
    }
}
