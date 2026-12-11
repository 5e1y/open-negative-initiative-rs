//! The system's calls where ONI ships no native code: no file manager, no Trash.

use std::io;
use std::path::{Path, PathBuf};

pub fn reveal(_path: &Path) {}

pub fn reveal_all(_paths: &[PathBuf]) {}

pub fn open_url(_url: &str) {}

pub fn show_folder(_path: &Path) {}

pub fn trash(_path: &Path) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "no system Trash on this system"))
}
