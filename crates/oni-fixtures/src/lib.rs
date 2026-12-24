//! The folders the checks read and never write, each named by a variable of the environment: a lookup answers `None`,
//! and prints why, when its folder is absent. Beside them, the empty scratch folder a check writes in.

pub mod dng;
#[cfg(unix)]
pub mod fifo;
pub mod rw2;
pub mod tiff;

use std::path::PathBuf;

/// Roll #8, the reference roll of Nikon NEFs.
pub const RAW_DIR: &str = "ONI_RAW_DIR";
/// The Lumix S1R calibration RW2s.
pub const LUMIX_DIR: &str = "ONI_LUMIX_DIR";
/// The roll of the billiard, its originals P1073620.RW2, the one frame whose balance its photographer set right by hand,
/// and P1073628.RW2, a night under sodium lamps.
pub const BILLIARD_DIR: &str = "ONI_BILLIARD_DIR";
/// The support folder of the app that edited that roll, holding the flat-field mask its frames name.
pub const BILLIARD_SUPPORT: &str = "ONI_BILLIARD_SUPPORT";
/// raw.pixls.us' Nikon Z 8 samples: one lossless NEF, one in each High Efficiency mode.
pub const NIKON_HE_DIR: &str = "ONI_NIKON_HE_DIR";

/// The folder `variable` names, whether or not it exists.
pub fn folder(variable: &str) -> Option<PathBuf> {
    std::env::var_os(variable).map(PathBuf::from)
}

/// The folder when it exists; otherwise `check` prints that it is skipped and gets `None`.
pub fn present(variable: &str, check: &str) -> Option<PathBuf> {
    let dir = folder(variable).filter(|d| d.is_dir());
    if dir.is_none() {
        println!("SKIPPED {check}: no folder named by {variable}");
    }
    dir
}

/// An empty folder of this run's own, `oni-<label>-<pid>` in the system's temporary folder; a label
/// stays unique among the checks of one test binary, which share its process.
pub fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oni-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The reference roll, or `None` after a skip line.
pub fn raw_dir(check: &str) -> Option<PathBuf> {
    present(RAW_DIR, check)
}

/// The Lumix calibration files, or `None` after a skip line.
pub fn lumix_dir(check: &str) -> Option<PathBuf> {
    present(LUMIX_DIR, check)
}

/// False, after a skip line, when `ONI_SKIP_HEAVY` is set: CI runners hold no frame-sized GPU work.
pub fn heavy(check: &str) -> bool {
    if std::env::var_os("ONI_SKIP_HEAVY").is_some() {
        println!("SKIPPED {check}: ONI_SKIP_HEAVY is set");
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_folder_skips_and_a_present_one_is_found() {
        // Cargo sets this one to the crate's own folder as it runs a test.
        assert_eq!(present("CARGO_MANIFEST_DIR", "probe"), Some(PathBuf::from(env!("CARGO_MANIFEST_DIR"))));
        // Twin: a variable naming no folder, or none set, is refused rather than handed on.
        assert_eq!(present("CARGO_PKG_NAME", "probe"), None);
        assert_eq!(present("ONI_FIXTURES_UNSET_VARIABLE", "probe"), None);
    }
}
