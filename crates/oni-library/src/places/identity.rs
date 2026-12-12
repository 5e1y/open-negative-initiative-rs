//! Where a favourite lives beyond its path: the volume it was seen on and its file id, read off the
//! system, and the lead they give once the folder is out of reach.

use super::{Place, Places, Volume};
use crate::navigator::Computer;
use crate::paths::{self, holds};
use std::path::Path;
use std::sync::Arc;

/// Names the volume a path lies on: the system's answer in the app, a check's own disk otherwise.
pub type Identify = Arc<dyn Fn(&str) -> Option<Volume> + Send + Sync>;

/// The system's `statfs` and `getattrlist` on macOS, the volume's serial number on Windows.
pub fn system() -> Identify {
    Arc::new(volume)
}

/// The volume and file id of `path` as the system reports them now, `None` when it does not answer.
pub fn place(path: &str, identify: &Identify) -> Option<Place> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(Place { path: path.to_owned(), volume: identify(path), file_id: file_id(path, &metadata) })
}

/// Where a folder out of reach seems to be now, by an identity kept here: offered, never followed
/// by itself. `from` moved to `to`, a whole volume's root or the favourite holding the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lead {
    pub from: String,
    pub to: String,
    pub volume: bool,
}

impl Places {
    /// Each place read again by `read` where its folder answers, else kept as known: a disk away, or
    /// another volume now under the same path, never erases the identity known.
    pub fn noted(&self, read: impl Fn(&str) -> Option<Place>) -> Places {
        let uuid = |p: &Place| p.volume.as_ref().and_then(|v| v.uuid.clone());
        let places = self
            .places
            .iter()
            .map(|known| match read(&known.path) {
                Some(now) if uuid(known).is_none() || uuid(known) == uuid(&now) => Place { path: known.path.clone(), ..now },
                _ => known.clone(),
            })
            .collect();
        Places { version: self.version, places }
    }

    /// Each identity of `noted` laid on the place of its path still held; whether one changed.
    pub fn take_identities(&mut self, noted: &Places) -> bool {
        let mut changed = false;
        for place in &mut self.places {
            let Some(now) = noted.places.iter().find(|n| n.path == place.path) else { continue };
            if (&now.volume, now.file_id) != (&place.volume, place.file_id) {
                (place.volume, place.file_id) = (now.volume.clone(), now.file_id);
                changed = true;
            }
        }
        changed
    }

    /// Its volume's UUID mounted under another name, else a favourite above it found by its file id
    /// on the same volume. Reads the disk: each mounted volume's identity, then a folder's.
    pub fn lead(&self, path: &str, computer: &Computer, mounted: &[String], identify: &Identify) -> Option<Lead> {
        self.by_volume(path, computer, mounted, identify).or_else(|| self.by_file_id(path, identify))
    }

    fn by_volume(&self, path: &str, computer: &Computer, mounted: &[String], identify: &Identify) -> Option<Lead> {
        let root = computer.volume_root(path)?;
        let uuid = self.places.iter().filter(|p| holds(&root, &p.path)).find_map(|place| place.volume.as_ref()?.uuid.clone())?;
        let known = |v: &str| identify(v).and_then(|v| v.uuid).is_some_and(|u| u == uuid);
        // Its own disk under its own name: whatever is gone moved on it, not with it.
        if Path::new(&root).is_dir() && known(&root) {
            return None;
        }
        let to = mounted.iter().find(|v| {
            !paths::same(v, &root) && computer.is_on_volume(v) && known(v) && Path::new(&paths::moved(path, &root, v)).is_dir()
        })?;
        Some(Lead { from: root, to: to.clone(), volume: true })
    }

    fn by_file_id(&self, path: &str, identify: &Identify) -> Option<Lead> {
        let place = self.places.iter().filter(|p| holds(&p.path, path) && p.file_id.is_some()).max_by_key(|p| p.path.len())?;
        let favourite = &place.path;
        let uuid = place.volume.as_ref()?.uuid.as_deref()?;
        if Path::new(favourite).exists() {
            return None;
        }
        // An id names a folder on one volume only: the nearest folder still there must be on it.
        let near = crate::absence::nearest_folder(favourite);
        if identify(&near).and_then(|v| v.uuid).as_deref() != Some(uuid) {
            return None;
        }
        let found = found_by_id(&near, place.file_id?)?;
        let fits = !in_a_trash(&found) && !paths::same(&found, favourite) && Path::new(&paths::moved(path, favourite, &found)).is_dir();
        fits.then(|| Lead { from: favourite.clone(), to: found, volume: false })
    }
}

/// A folder in the system's Trash was thrown away, not moved: never offered as its new place.
fn in_a_trash(path: &str) -> bool {
    path.split(['/', '\\']).any(|part| matches!(part, ".Trash" | ".Trashes" | "$RECYCLE.BIN"))
}

/// The folder holding the id `id` on the volume of `near`: among `near`'s folders, as a rename in
/// the Finder leaves it, else wherever the volume says it moved. Reads the disk.
#[cfg(unix)]
fn found_by_id(near: &str, id: u64) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let device = std::fs::metadata(near).ok()?.dev();
    let beside = std::fs::read_dir(near).ok()?.flatten().find_map(|entry| {
        let m = std::fs::symlink_metadata(entry.path()).ok()?;
        (m.is_dir() && m.ino() == id && m.dev() == device).then(|| paths::canonical(&entry.path()))
    });
    beside.or_else(|| by_volume_id(device, id))
}

/// As on the Mac: among `near`'s folders, else where the volume opens the id, by its final path.
#[cfg(windows)]
fn found_by_id(near: &str, id: u64) -> Option<String> {
    let serial = win32::by_handle(near)?.dwVolumeSerialNumber;
    let beside = std::fs::read_dir(near).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        let info = win32::by_handle(&path.to_string_lossy())?;
        (path.is_dir() && win32::index(&info) == id && info.dwVolumeSerialNumber == serial).then(|| paths::canonical(&path))
    });
    beside.or_else(|| win32::by_volume_id(near, id))
}

#[cfg(not(any(unix, windows)))]
fn found_by_id(_: &str, _: u64) -> Option<String> {
    None
}

/// `/.vol/<device>/<id>` opened and asked its path, as the Mac keeps every object reachable by id.
#[cfg(target_os = "macos")]
fn by_volume_id(device: u64, id: u64) -> Option<String> {
    use std::ffi::{CStr, CString};
    let at = CString::new(format!("/.vol/{device}/{id}")).ok()?;
    // SAFETY: a NUL-terminated path; the descriptor is closed below on every path out.
    let fd = unsafe { libc::open(at.as_ptr(), libc::O_RDONLY) };
    if fd < 0 {
        return None;
    }
    let mut buffer = [0 as libc::c_char; libc::PATH_MAX as usize];
    // SAFETY: `F_GETPATH` writes at most `PATH_MAX` bytes, NUL-terminated, into the buffer.
    let got = unsafe { libc::fcntl(fd, libc::F_GETPATH, buffer.as_mut_ptr()) };
    // SAFETY: `fd` was opened above and is closed once.
    unsafe { libc::close(fd) };
    if got < 0 {
        return None;
    }
    // SAFETY: on success the buffer holds a NUL-terminated path.
    let path = unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy().into_owned();
    Path::new(&path).is_dir().then(|| paths::canonical(Path::new(&path)))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn by_volume_id(_: u64, _: u64) -> Option<String> {
    None
}

#[cfg(unix)]
fn file_id(_: &str, metadata: &std::fs::Metadata) -> Option<u64> {
    Some(std::os::unix::fs::MetadataExt::ino(metadata))
}

#[cfg(windows)]
fn file_id(path: &str, _: &std::fs::Metadata) -> Option<u64> {
    win32::by_handle(path).map(|info| win32::index(&info))
}

#[cfg(not(any(unix, windows)))]
fn file_id(_: &str, _: &std::fs::Metadata) -> Option<u64> {
    None
}

/// `statfs` names the mount, `getattrlist` on the mount its UUID, which survives a rename or "T7 1".
#[cfg(target_os = "macos")]
fn volume(path: &str) -> Option<Volume> {
    use std::ffi::{CStr, CString, c_void};
    let text = CString::new(path).ok()?;
    // SAFETY: `statfs` fills the zeroed struct it is handed, read only on success.
    let mut fs: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(text.as_ptr(), &mut fs) } != 0 {
        return None;
    }
    // SAFETY: the kernel writes a NUL-terminated mount path into the fixed array.
    let mount = unsafe { CStr::from_ptr(fs.f_mntonname.as_ptr()) }.to_string_lossy().into_owned();
    #[repr(C)]
    struct Answer {
        length: u32,
        uuid: [u8; 16],
    }
    let mut list = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: 0,
        volattr: libc::ATTR_VOL_INFO | libc::ATTR_VOL_UUID,
        dirattr: 0,
        fileattr: 0,
        forkattr: 0,
    };
    let mut answer = Answer { length: 0, uuid: [0; 16] };
    let root = CString::new(mount.clone()).ok()?;
    // SAFETY: both pointers are to live structs of the sizes given; the answer is read only on success.
    let got = unsafe {
        libc::getattrlist(
            root.as_ptr(),
            (&mut list as *mut libc::attrlist).cast::<c_void>(),
            (&mut answer as *mut Answer).cast::<c_void>(),
            std::mem::size_of::<Answer>(),
            0,
        )
    };
    let uuid = (got == 0 && answer.length as usize >= std::mem::size_of::<Answer>() && answer.uuid != [0; 16])
        .then(|| uuid_text(&answer.uuid));
    Some(Volume { uuid, mount })
}

#[cfg(windows)]
use win32::volume;

#[cfg(not(any(target_os = "macos", windows)))]
fn volume(_: &str) -> Option<Volume> {
    None
}

#[cfg(windows)]
mod win32 {
    use super::Volume;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_DESCRIPTOR, FILE_ID_DESCRIPTOR_0, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FileIdType,
        GetFileInformationByHandle, GetFinalPathNameByHandleW, GetVolumePathNameW, OpenFileById,
    };

    /// The index NTFS keeps for a file or a folder through a rename or a move on its volume.
    pub(super) fn index(info: &BY_HANDLE_FILE_INFORMATION) -> u64 {
        (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow)
    }

    /// The folder holding `id` on `near`'s volume, opened by its id and named by its final path.
    pub(super) fn by_volume_id(near: &str, id: u64) -> Option<String> {
        let hint = std::fs::OpenOptions::new().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(near).ok()?;
        let descriptor = FILE_ID_DESCRIPTOR {
            dwSize: std::mem::size_of::<FILE_ID_DESCRIPTOR>() as u32,
            Type: FileIdType,
            Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: id as i64 },
        };
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        // SAFETY: the hint handle lives as long as `hint`; the descriptor is read during the call alone.
        let opened = unsafe { OpenFileById(hint.as_raw_handle(), &descriptor, 0, share, std::ptr::null(), FILE_FLAG_BACKUP_SEMANTICS) };
        if opened == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: a handle just opened and owned by no one else, closed when `found` drops.
        let found = unsafe { std::fs::File::from_raw_handle(opened) };
        let mut name = vec![0u16; 32_768];
        // SAFETY: the buffer's length is handed with it; the answer counts what was written.
        let written = unsafe { GetFinalPathNameByHandleW(found.as_raw_handle(), name.as_mut_ptr(), name.len() as u32, 0) } as usize;
        if written == 0 || written >= name.len() {
            return None;
        }
        let text = String::from_utf16_lossy(&name[..written]);
        let path = std::path::Path::new(text.strip_prefix(r"\\?\").unwrap_or(&text));
        path.is_dir().then(|| crate::paths::canonical(path))
    }

    /// The file's index and its volume's serial number; a folder opens only with backup semantics.
    pub(super) fn by_handle(path: &str) -> Option<BY_HANDLE_FILE_INFORMATION> {
        let file = std::fs::OpenOptions::new().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path).ok()?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the handle lives as long as `file`; the struct is written only on success.
        (unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } != 0).then_some(info)
    }

    /// The mount `GetVolumePathNameW` names, and the serial number, which a new drive letter keeps.
    pub(super) fn volume(path: &str) -> Option<Volume> {
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        let mut mount = vec![0u16; 1024];
        // SAFETY: `wide` is NUL-terminated; the answer fits the buffer's length, handed with it.
        if unsafe { GetVolumePathNameW(wide.as_ptr(), mount.as_mut_ptr(), mount.len() as u32) } == 0 {
            return None;
        }
        let end = mount.iter().position(|&c| c == 0).unwrap_or(mount.len());
        let mount = crate::paths::normal(&String::from_utf16_lossy(&mount[..end])).into_owned();
        let serial = by_handle(path).map(|info| info.dwVolumeSerialNumber);
        Some(Volume { uuid: serial.map(|s| format!("{:04X}-{:04X}", s >> 16, s & 0xFFFF)), mount })
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn uuid_text(bytes: &[u8; 16]) -> String {
    let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}

