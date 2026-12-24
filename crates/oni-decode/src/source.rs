//! How LibRaw reaches a file: by its name, or by a handle Rust opened. Windows takes the handle alone, a `char*` name
//! passing through the ANSI code page and stopping at 260 characters, and LibRaw's own open refusing any move of the file.

use crate::DecodeError;
use crate::share::Reading;
use std::ffi::CString;
use std::os::raw::{c_char, c_void};
use std::path::Path;

/// LibRaw's `LIBRAW_IO_ERROR`, what its own open answers for a file it cannot read.
pub(crate) const IO_ERROR: i32 = -100009;

unsafe extern "C" {
    fn oni_stream(handle: isize, place: *mut u64) -> *mut c_void;
    fn oni_stream_free(stream: *mut c_void);
}

/// The two ways in; `PLATFORM` is the one this system reads a head by, `WHOLE` the one it decodes by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    Name,
    Handle,
}

impl Route {
    pub(crate) const PLATFORM: Route = if cfg!(windows) { Route::Handle } else { Route::Name };
    /// By handle on a phone, so `share` follows it from one end to the other.
    pub(crate) const WHOLE: Route = if cfg!(target_os = "macos") { Route::Name } else { Route::Handle };
}

/// A file ready for the shim: its name, and the stream over its handle on the handle route. The stream leaves its place
/// in `reading`, so whoever takes it frees it before this is dropped.
pub(crate) struct Source {
    name: CString,
    stream: *mut c_void,
    reading: Option<Reading>,
}

impl Source {
    pub(crate) fn open(path: &Path, route: Route) -> Result<Source, DecodeError> {
        match route {
            Route::Name => {
                let name = CString::new(name_bytes(path)).map_err(|_| DecodeError(-3))?;
                Ok(Source { name, stream: std::ptr::null_mut(), reading: None })
            }
            Route::Handle => {
                // Rust's open shares the file for reading, writing and deleting, and takes long paths.
                let file = std::fs::File::open(path).map_err(|_| DecodeError(IO_ERROR))?;
                let reading = Reading::of(path, &file).map_err(|_| DecodeError(IO_ERROR))?;
                let stream = unsafe { oni_stream(raw(file), reading.place().as_ptr()) };
                if stream.is_null() {
                    return Err(DecodeError(IO_ERROR));
                }
                Ok(Source { name: CString::default(), stream, reading: Some(reading) })
            }
        }
    }

    pub(crate) fn name(&self) -> *const c_char {
        self.name.as_ptr()
    }

    /// The file told as its pixels are read by `unpack`, then as nothing is left of it to read.
    pub(crate) fn told<T>(&self, unpack: impl FnOnce() -> T) -> T {
        self.reading.iter().for_each(Reading::pixels);
        let read = unpack();
        self.reading.iter().for_each(Reading::past);
        read
    }

    /// The stream, handed to the shim, which frees it from then on; null on the name route.
    pub(crate) fn take(&mut self) -> *mut c_void {
        std::mem::replace(&mut self.stream, std::ptr::null_mut())
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        if !self.stream.is_null() {
            unsafe { oni_stream_free(self.stream) };
        }
    }
}

/// The name's own bytes, so a name that is not UTF-8 still names its file.
#[cfg(unix)]
fn name_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn name_bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().as_bytes().to_vec()
}

#[cfg(windows)]
fn raw(file: std::fs::File) -> isize {
    use std::os::windows::io::IntoRawHandle;
    file.into_raw_handle() as isize
}

#[cfg(unix)]
fn raw(file: std::fs::File) -> isize {
    use std::os::unix::io::IntoRawFd;
    file.into_raw_fd() as isize
}

#[cfg(test)]
pub(crate) mod tests;
