//! What every window's export card keeps: its preferences' keys, the presets saved, where a profile is installed.

pub mod kept;
pub mod papers;

use std::path::{Path, PathBuf};

pub const PROOF_COLOUR_ONLY: &str = "proofColourOnly";
pub const SCREEN_GAMUT: &str = "screenGamutWarning";
pub const ARTIST: &str = "exportArtist";
pub const COPYRIGHT: &str = "exportCopyright";
pub const LAST_PROFILE: &str = "exportLastProfile";

/// The person's own profile folder, where a profile loaded is installed.
pub fn user_profiles(support: &Path) -> PathBuf {
    if cfg!(target_os = "macos")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join("Library/ColorSync/Profiles");
    }
    support.join("Profiles")
}
