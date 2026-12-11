//! The settings copy on the system's board under ONI's own type, so a copy crosses windows, launches and builds and a
//! text paste is never taken for one; a scripted run keeps a board named after its support folder, never the person's.

use objc2::rc::Retained;
use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;

/// The settings of this format, under a type of their own: an earlier build reads only `FORMER`.
pub const SETTINGS: &str = "app.opennegative.settings.2";
/// The settings an earlier build copied: read, never written.
pub const FORMER: &str = "app.opennegative.settings";

fn board() -> Retained<NSPasteboard> {
    let scripted = std::env::var_os("ONI_STUDIO_STEPS").is_some();
    match std::env::var("ONI_SUPPORT").ok().filter(|_| scripted) {
        Some(support) => {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            support.hash(&mut h);
            NSPasteboard::pasteboardWithName(&NSString::from_str(&format!("app.opennegative.checks.{:x}", h.finish())))
        }
        None => NSPasteboard::generalPasteboard(),
    }
}

/// The board's count, which every write by any app moves on.
pub fn count() -> i64 {
    board().changeCount() as i64
}

/// The settings text laid on the board, the board's count after it.
pub fn write(text: &str) -> i64 {
    let board = board();
    board.clearContents();
    board.setString_forType(&NSString::from_str(text), &NSString::from_str(SETTINGS));
    board.changeCount() as i64
}

/// The settings text on the board: this format's, else an earlier build's.
pub fn settings() -> Option<String> {
    let board = board();
    let read = |kind: &str| board.stringForType(&NSString::from_str(kind)).map(|s| s.to_string());
    read(SETTINGS).or_else(|| read(FORMER))
}
