//! The folder a batch is written into, asked of AppKit's open panel with the words saying what it waits for, which
//! GPUI's own prompt has no room for; in a scripted run, a step names the file or folder in the panel's place.

use block2::RcBlock;
use futures::channel::oneshot;
use objc2::rc::Retained;
use objc2::{class, msg_send};
use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel};
use objc2_foundation::NSString;
use oni_i18n::tr;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;

thread_local! {
    static SCRIPTED: RefCell<Option<oneshot::Sender<Option<PathBuf>>>> = const { RefCell::new(None) };
}

/// In a scripted run, the answer its step gives in place of the panel a press asks; none outside a script.
pub fn scripted() -> Option<oneshot::Receiver<Option<PathBuf>>> {
    std::env::var_os("ONI_STUDIO_STEPS")?;
    let (answer, asked) = oneshot::channel();
    SCRIPTED.set(Some(answer));
    Some(asked)
}

/// A scripted run's answer to the panel standing: the file or the folder named, none as Cancel.
pub fn answer(named: Option<PathBuf>) {
    if let Some(answer) = SCRIPTED.take() {
        let _ = answer.send(named);
    }
}

/// What the panel asks over the files for `count` photos.
pub fn question(count: usize) -> String {
    oni_i18n::tr!("Where should the {count} files be written?", count = count)
}

/// A folder asked for `count` photos, Export on its button; none once the panel is cancelled. It runs on the main thread
/// outside any update of the app, as the panel's opening moves the window's focus at once.
pub fn ask_folder(count: usize) -> oneshot::Receiver<Option<PathBuf>> {
    let (done, asked) = oneshot::channel();
    // openPanel may answer nil despite its nonnull annotation.
    let panel: Option<Retained<NSOpenPanel>> = unsafe { msg_send![class!(NSOpenPanel), openPanel] };
    let Some(panel) = panel else { return asked };
    panel.setCanChooseFiles(false);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(false);
    panel.setCanCreateDirectories(true);
    panel.setMessage(Some(&NSString::from_str(&question(count))));
    panel.setPrompt(Some(&NSString::from_str(tr("Export"))));
    let done = Cell::new(Some(done));
    let handler = RcBlock::new({
        let panel = panel.clone();
        move |response: NSModalResponse| {
            let Some(done) = done.take() else { return };
            let folder = (response == NSModalResponseOK).then(|| panel.URLs().iter().find_map(|url| url.to_file_path())).flatten();
            let _ = done.send(folder);
        }
    });
    panel.beginWithCompletionHandler(&handler);
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_asked_says_how_many_files_it_will_hold() {
        assert_eq!(question(12), "Where should the 12 files be written?");
        // Twin: another count is said as it is, never the first one asked.
        assert_ne!(question(3), question(12));
    }
}
