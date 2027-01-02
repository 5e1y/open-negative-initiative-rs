//! What a thumbnail's file depicts, written in its own JPEG: a photo whose file already depicts it as it now reads is
//! never drawn again, so a gesture that leaves its picture alone (a medal, a digital roll prepared) costs no render.

use oni_settings::{ConversionMode, PipelineSettings};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::AtomicUsize;

/// The thumbnails drawn through a decode or a scan since the launch, which a check counts.
pub static DRAWN: AtomicUsize = AtomicUsize::new(0);

/// The comment's head that names what the picture depicts; JPEG readers skip a comment.
const MARK: &[u8] = b"oni-depicts ";
/// Comments sit right after the start of the image: its head holds them whole.
const HEAD: u64 = 512;

/// Bumped whenever a film the app lays on a digital photo develops the same settings into other pixels, so a picture
/// drawn before is told apart.
pub const FILMED: u32 = 9;

/// Bumped whenever a scanned colour negative of the same settings prints into other pixels, its rests and its colour laws
/// moving with the app, so a picture drawn before is told apart.
pub const COLOURED: u32 = 5;

/// The generation of the pixels `mode` develops the same settings into; none where no build ever moved them.
pub fn generation(mode: ConversionMode) -> Option<u32> {
    match mode {
        ConversionMode::Negative => Some(COLOURED),
        _ => mode.is_digital().then_some(FILMED),
    }
}

/// The scan as its file holds it, an unconverted photo's tile whatever its settings, under the app's version so an
/// update draws a tile again at its next gesture.
pub(crate) fn of_scan() -> String {
    format!("{} scan", env!("CARGO_PKG_VERSION"))
}

/// The look `settings` develop on the per-pixel pipeline, every field a tile's render reads.
pub(crate) fn of_look(settings: &PipelineSettings) -> String {
    let bytes = serde_json::to_vec(&settings.per_pixel_only()).unwrap_or_default();
    let filmed = generation(settings.mode).map_or_else(String::new, |g| format!(" film {g}"));
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    format!("{}{filmed} look {hash:016x}", env!("CARGO_PKG_VERSION"))
}

/// Whether a file depicting `held` shows the photo as `settings` read: its scan while it is unconverted, else their look.
pub fn current(held: &str, settings: &PipelineSettings) -> bool {
    (held == of_scan() && !crate::scans::is_converted(settings)) || held == of_look(settings)
}

/// `jpeg` with `depicts` in a comment after its start of image and its JFIF header, which readers expect first.
pub fn stamped(jpeg: &[u8], depicts: &str) -> Vec<u8> {
    let body = [MARK, depicts.as_bytes()].concat();
    let Ok(length) = u16::try_from(body.len() + 2) else { return jpeg.to_vec() };
    let Some(at) = after_jfif(jpeg) else { return jpeg.to_vec() };
    let mut out = Vec::with_capacity(jpeg.len() + body.len() + 4);
    out.extend_from_slice(&jpeg[..at]);
    out.extend_from_slice(&[0xFF, 0xFE]);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&jpeg[at..]);
    out
}

/// What the file kept under `key` depicts; `None` for none, or one written before its files said.
pub(crate) fn depicted(support: &Path, key: &str) -> Option<String> {
    let mut head = Vec::new();
    std::fs::File::open(super::file(support, key)).ok()?.take(HEAD).read_to_end(&mut head).ok()?;
    said(&head)
}

/// The depiction among the comments and application segments a JPEG opens on.
fn said(jpeg: &[u8]) -> Option<String> {
    let mut at = 2;
    (jpeg.get(..2)? == [0xFF, 0xD8]).then_some(())?;
    while let [0xFF, marker, high, low, ..] = *jpeg.get(at..)? {
        let end = at + 2 + usize::from(u16::from_be_bytes([high, low]));
        match marker {
            0xFE => {
                if let Some(text) = jpeg.get(at + 4..end)?.strip_prefix(MARK) {
                    return String::from_utf8(text.to_vec()).ok();
                }
            }
            0xE0..=0xEF => {}
            _ => return None,
        }
        at = end;
    }
    None
}

/// The offset past the start of image and a JFIF header right after it.
fn after_jfif(jpeg: &[u8]) -> Option<usize> {
    (jpeg.get(..2)? == [0xFF, 0xD8]).then_some(())?;
    match jpeg.get(2..6)? {
        [0xFF, 0xE0, high, low] => Some(4 + usize::from(u16::from_be_bytes([*high, *low]))).filter(|end| *end <= jpeg.len()),
        _ => Some(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::Screen;

    fn picture() -> Vec<u8> {
        let rgba: Vec<u8> = (0..24 * 16).flat_map(|i| [(i % 251) as u8, 90, 200, 255]).collect();
        super::super::jpeg(&rgba, 24, 16).expect("a JPEG")
    }

    #[test]
    fn a_thumbnail_says_what_it_depicts_and_reads_as_the_same_picture() {
        let dir = std::env::temp_dir().join(format!("oni-depiction-{}", std::process::id()));
        let plain = picture();
        let digital = PipelineSettings::rest(ConversionMode::Digital, false);
        let look = of_look(&digital);
        super::super::persist(&dir, "print", &stamped(&plain, &look)).unwrap();
        assert_eq!(depicted(&dir, "print").as_deref(), Some(look.as_str()));
        assert_eq!(super::super::load(&dir, "print", Screen::Srgb), super::super::decoded(&plain, Screen::Srgb), "the comment moves no pixel");
        assert!(current(&look, &digital));
        // Twin: a file written before its files said depicts nothing, and is drawn again.
        super::super::persist(&dir, "older", &plain).unwrap();
        assert_eq!(depicted(&dir, "older"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_look_moved_is_drawn_again_and_a_scan_stands_while_unconverted() {
        let rest = PipelineSettings::rest(ConversionMode::Digital, false);
        let mut moved = rest.clone();
        moved.density += 0.5;
        assert!(current(&of_look(&rest), &rest));
        // Twin: its density moved, the look a file depicts is no longer the photo's.
        assert!(!current(&of_look(&rest), &moved));
        let mut sharper = rest.clone();
        sharper.sharpen.amount += 0.5;
        assert!(current(&of_look(&rest), &sharper), "a tile's render reads no sharpening");
        assert!(!current(&of_look(&rest).replace(&format!(" film {FILMED}"), ""), &rest), "a tile its films drew before they changed");
        let negative = PipelineSettings::rest(ConversionMode::Negative, true);
        assert!(!current(&of_look(&negative).replace(&format!(" film {COLOURED}"), ""), &negative), "a negative's tile drawn before its colour laws");
        let unconverted = oni_core::parameters::unconverted(&rest);
        assert!(current(&of_scan(), &unconverted), "an unconverted photo's tile is its scan, whatever its mode");
        assert!(crate::scans::is_converted(&moved) && !current(&of_scan(), &moved), "twin: a converted photo is drawn on its look");
    }
}
