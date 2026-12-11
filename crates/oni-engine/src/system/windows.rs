//! The system's calls on Windows: the Explorer and the Recycle Bin.

use std::io;
use std::path::{Path, PathBuf};

/// Explorer selects one file a call: the first stands for the scope.
pub fn reveal_all(paths: &[PathBuf]) {
    if let Some(first) = paths.first() {
        reveal(first);
    }
}

pub fn reveal(path: &Path) {
    use std::os::windows::process::CommandExt;
    let mut explorer = std::process::Command::new("explorer");
    explorer.raw_arg(super::explorer_select(path));
    let _ = super::launched(explorer);
}

pub fn open_url(url: &str) {
    let mut explorer = std::process::Command::new("explorer");
    explorer.arg(url);
    let _ = super::launched(explorer);
}

pub fn show_folder(path: &Path) {
    let mut explorer = std::process::Command::new("explorer");
    explorer.arg(super::explorer_path(path));
    let _ = super::launched(explorer);
}

pub fn trash(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::*;
    // The source list ends with two NULs; `FOF_ALLOWUNDO` sends it to the Recycle Bin.
    let mut from: Vec<u16> = std::path::absolute(path)?.as_os_str().encode_wide().collect();
    from.extend([0, 0]);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as u16,
        ..Default::default()
    };
    // SAFETY: `op` and the list it points at live until the call returns.
    let code = unsafe { SHFileOperationW(&mut op) };
    if code == 0 && op.fAnyOperationsAborted == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!("SHFileOperationW failed with {code}")))
    }
}
