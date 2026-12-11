//! Help: each block's note, its card and its demo, the manual's window and the diagnostic log's.

pub mod notes;
pub mod card;
pub mod demos;
pub mod diagnostic;
pub mod manual;

/// Whether `window` is one of help's own beside the main window, which outlives none of them.
pub fn beside(window: gpui::AnyWindowHandle) -> bool {
    manual::is(window) || diagnostic::is(window)
}
