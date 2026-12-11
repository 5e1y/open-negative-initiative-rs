//! One app at a time on a support folder: a lock the system lifts when the process ends, a crash included, so a second
//! launch never writes over what the first one holds in memory.

use oni_i18n::tr;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

/// The lock's file in the support folder, which this app alone reads.
pub const FILE: &str = "instance.lock";

/// The lock, held while this value lives.
pub struct Instance {
    _file: File,
}

pub enum Held {
    Mine(Instance),
    /// Another process holds the folder.
    Elsewhere,
    /// The lock could not be taken at all: a support folder that refuses files writes nothing either.
    Unknown(std::io::Error),
}

pub fn hold(support: &Path) -> Held {
    let opened = std::fs::create_dir_all(support)
        .and_then(|()| OpenOptions::new().read(true).write(true).create(true).truncate(false).open(support.join(FILE)));
    let file = match opened {
        Ok(file) => file,
        Err(e) => return Held::Unknown(e),
    };
    match file.try_lock() {
        Ok(()) => Held::Mine(Instance { _file: file }),
        Err(TryLockError::WouldBlock) => Held::Elsewhere,
        Err(TryLockError::Error(e)) => Held::Unknown(e),
    }
}

/// The second launch's words, in the log and, for a launch by hand, in a window of the system's.
pub fn refused(support: &Path) {
    let preferences = oni_engine::preferences::Preferences::load(support);
    oni_i18n::set(oni_engine::language::resolved(oni_engine::language::chosen(&preferences)));
    let (title, message) = (tr("Open Negative Initiative is already open"), tr("Switch to its window: two copies at once would write over each other's work."));
    oni_engine::timing::shown(title, message);
    oni_engine::timing::flush();
    if std::env::var_os("ONI_BACKGROUND").is_none_or(|v| v != "1") {
        oni_engine::system::alert(title, message);
    }
}
