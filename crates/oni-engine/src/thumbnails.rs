//! `Thumbnails`: one JPEG per photo in a durable support folder, named by its fingerprint (`key`), and
//! the memory over it. A tile reads that folder; a render runs only in the pass or after an edit.

use crate::display::Screen;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The long side in pixels, the only size produced or held.
pub const SIDE: usize = 320;
/// Not told from 0.8 at a tile's size, and 37 % lighter.
pub const COMPRESSION: f64 = 0.6;

/// Durable, not the purgeable caches, or a large library redraws for hours;
/// kept off a Windows profile that roams.
pub fn directory(support: &Path) -> PathBuf {
    crate::system::local_support(support).join("Thumbnails")
}

/// `fileName(fingerprint:)`, the fingerprint and nothing else, in a name every file system takes: a
/// byte outside letters, digits, `-`, `.` and the space is written `_` and its hex, an EXIF date's `:` too.
pub fn file_name(fingerprint: &str) -> String {
    let mut name = String::with_capacity(fingerprint.len() + 4);
    for byte in fingerprint.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b' ' => name.push(char::from(byte)),
            _ => name.push_str(&format!("_{byte:02x}")),
        }
    }
    name + ".jpg"
}

/// The name a tile is kept and shown under: the fingerprint, or for a print two rows hold (a copy,
/// a backup) the print and the path, so an edit on one copy never shows on the other's tile.
pub fn key(fingerprint: &str, path: &str, copies: &HashSet<String>) -> String {
    if !copies.contains(fingerprint) {
        return fingerprint.to_owned();
    }
    let hash = oni_library::paths::normal(path).bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{fingerprint}~{hash:016x}")
}

/// The files a row keeps from the sweep: its print's and its own key's.
pub(crate) fn claims(fingerprint: &str, key: &str) -> [String; 2] {
    [file_name(fingerprint), file_name(key)]
}

/// Where a thumbnail is written.
pub fn file(support: &Path, fingerprint: &str) -> PathBuf {
    directory(support).join(file_name(fingerprint))
}

/// The file a tile reads, when one was written.
pub(crate) fn held(support: &Path, fingerprint: &str) -> Option<PathBuf> {
    Some(file(support, fingerprint)).filter(|p| p.is_file())
}

/// The tile gone, so none older than the photo's settings shows.
pub fn forget(support: &Path, fingerprint: &str) {
    let _ = std::fs::remove_file(file(support, fingerprint));
}

/// The sRGB JPEG of an encoded frame at `COMPRESSION`, alpha dropped.
pub fn jpeg(rgba: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    let (w, h) = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
    if width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return None;
    }
    let mut out = Vec::new();
    let quality = (COMPRESSION * 100.0).round() as u8;
    jpeg_encoder::Encoder::new(&mut out, quality).encode(rgba, w, h, jpeg_encoder::ColorType::Rgba).ok()?;
    Some(out)
}

/// Written whole through a sibling of its own (`write_atomically`), so a tile never reads half a
/// file and a full disk leaves nothing behind.
pub fn persist(support: &Path, fingerprint: &str, data: &[u8]) -> std::io::Result<()> {
    let folder = directory(support);
    std::fs::create_dir_all(&folder)?;
    oni_settings::atomic::write_atomically(&folder.join(file_name(fingerprint)), data)
}

/// A held file decoded to RGBA for `screen`, its sRGB carried to the screen's primaries once here
/// so the grid never matches a tile at each frame.
pub fn load(support: &Path, fingerprint: &str, screen: Screen) -> Option<(Vec<u8>, usize, usize)> {
    let data = std::fs::read(held(support, fingerprint)?).ok()?;
    decoded(&data, screen)
}

/// `load` of a file that depicts the photo as `settings` read, none of one a later edit left behind.
pub fn load_current(support: &Path, key: &str, settings: &oni_settings::PipelineSettings, screen: Screen) -> Option<(Vec<u8>, usize, usize)> {
    depicted(support, key).filter(|held| current(held, settings))?;
    load(support, key, screen)
}

pub fn decoded(data: &[u8], screen: Screen) -> Option<(Vec<u8>, usize, usize)> {
    let mut decoder = jpeg_decoder::Decoder::new(data);
    let pixels = decoder.decode().ok()?;
    let info = decoder.info()?;
    let (w, h) = (usize::from(info.width), usize::from(info.height));
    let rgba: Vec<u8> = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => pixels.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        jpeg_decoder::PixelFormat::L8 => pixels.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        _ => return None,
    };
    Some((to_screen(rgba, screen), w, h))
}

mod drawing;
pub use drawing::{Drawn, Rgba, Sizing, developed, drawn, framed, pictured, print};
mod screen;
pub(crate) use screen::{ToScreen, to_screen};
pub use screen::from_screen;
mod depiction;
mod sweep;
pub(crate) use sweep::{SWEPT, sweep};
#[cfg(test)]
pub(crate) use sweep::FRESH;
pub use depiction::{DRAWN, current, stamped};
pub(crate) use depiction::{depicted, of_look, of_scan};

#[cfg(test)]
mod criterion;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_thumbnails_file_is_its_photos_fingerprint_and_nothing_else() {
        // A date or a size in the name would redraw a library on every edit.
        let name = file_name("4096-2026:06:18 14:32:10");
        assert_eq!(name, "4096-2026_3a06_3a18 14_3a32_3a10.jpg");
        assert_ne!(file_name("9999-2026:06:18 15:00:00"), name);
        assert!(!name.contains(&SIDE.to_string()));
        // Twin: a separator in a fingerprint never reaches the name, which would open a folder.
        assert!(!file_name("a/b").trim_end_matches(".jpg").contains('/'));
        // Two fingerprints never share a name: the escape's own `_` is escaped.
        assert_ne!(file_name("a:b"), file_name("a_3ab"));
    }

    #[test]
    fn two_copies_of_one_file_keep_a_tile_each() {
        let copies = HashSet::from(["4096-no-date-9f".to_owned()]);
        let (mac, backup) = (key("4096-no-date-9f", "/Users/a/Roll 8/A.tif", &copies), key("4096-no-date-9f", "/Volumes/T7/Roll 8/A.tif", &copies));
        assert!(mac != backup && mac.starts_with("4096-no-date-9f~"), "{mac} {backup}");
        assert_eq!(key("4096-no-date-9f", "/Users/a/Roll 8/A.tif", &copies), mac, "a copy keeps its name");
        // Twin: a print no other row holds keeps its name, the print alone.
        assert_eq!(key("2048-no-date-1a", "/Users/a/Roll 8/B.tif", &copies), "2048-no-date-1a");
    }

    /// Windows refuses `:` in a name (NTFS reads a stream after it), so a dated photo had no tile there.
    #[test]
    fn a_dated_fingerprint_persists_on_every_platform() {
        let support = std::env::temp_dir().join(format!("oni-app-dated-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&support);
        let dated = "25331200-2026:06:18 14:32:10-9f3a";
        let rgba = vec![200u8; 16 * 16 * 4];
        let data = jpeg(&rgba, 16, 16).unwrap();
        persist(&support, dated, &data).expect("a dated fingerprint persists");
        assert!(held(&support, dated).is_some() && load(&support, dated, Screen::Srgb).is_some());
        let name = file_name(dated);
        assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b"-. _".contains(&b)), "{name}");
        // Twin: the fingerprint itself as a name keeps the colons, which every Windows volume refuses.
        assert!(format!("{dated}.jpg").contains(':'));
        forget(&support, dated);
        assert!(!held(&support, dated).is_some());
        let _ = std::fs::remove_dir_all(&support);
    }

    #[test]
    fn a_tile_written_reads_back_and_a_missing_one_reads_nothing() {
        let support = std::env::temp_dir().join(format!("oni-app-thumbs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&support);
        let (w, h) = (SIDE, 213);
        // A smooth ramp, as a photograph is: hard edges spread across channels by chroma subsampling.
        let rgba: Vec<u8> = (0..w * h).flat_map(|i| [(i % w * 255 / w) as u8, 128, 64, 255]).collect();
        let data = jpeg(&rgba, w, h).unwrap();
        persist(&support, "123-no-date-abc", &data).unwrap();
        assert!(held(&support, "123-no-date-abc").is_some());
        let (back, bw, bh) = load(&support, "123-no-date-abc", Screen::Srgb).unwrap();
        assert_eq!((bw, bh, back.len()), (w, h, w * h * 4));
        let error = back.chunks_exact(4).zip(rgba.chunks_exact(4)).map(|(a, b)| (i32::from(a[1]) - i32::from(b[1])).abs()).max().unwrap();
        assert!(error <= 12, "a flat channel survives the JPEG within {error}");
        // Twin: another fingerprint finds no file, so a tile waits for the pass instead of showing another photo.
        assert!(load(&support, "124-no-date-abc", Screen::Srgb).is_none());
        let _ = std::fs::remove_dir_all(&support);
    }

    #[test]
    fn a_tile_an_edit_left_behind_is_never_loaded_as_current() {
        use oni_settings::{ConversionMode, PipelineSettings};
        let support = std::env::temp_dir().join(format!("oni-app-current-{}", std::process::id()));
        let rest = PipelineSettings::rest(ConversionMode::Digital, false);
        let data = jpeg(&vec![120u8; 16 * 16 * 4], 16, 16).unwrap();
        persist(&support, "print", &stamped(&data, &of_look(&rest))).unwrap();
        assert!(load_current(&support, "print", &rest, Screen::Srgb).is_some(), "the file depicts the photo as it reads");
        let mut edited = rest.clone();
        edited.density += 0.5;
        assert!(load_current(&support, "print", &edited, Screen::Srgb).is_none(), "an edit left it behind");
        // Twin: read whatever it depicts, the file left behind still loads.
        assert!(load(&support, "print", Screen::Srgb).is_some());
        let _ = std::fs::remove_dir_all(&support);
    }

}
