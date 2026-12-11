//! A folder asked for by hand, looked at off the interface thread before it opens: gone or denied, another app's
//! library, or a whole disk or the home, asked first since every folder on it is read.

use crate::studio::Studio;
use gpui::{Context, PromptLevel, Window};
use oni_i18n::{named, tr};
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::presence::{self, Away, Presence};
use std::path::{Path, PathBuf};

/// What a folder asked for opens, once looked at on the disk.
enum Looked {
    Open { folder: String, wide: bool },
    Refused { path: String, state: Presence },
    /// A Photos or Photo Booth library: its photos are its app's to change.
    Package(String),
}

/// The folder asked for as the disk holds it. Reads the disk.
fn looked(asked: &Path, computer: &Computer) -> Looked {
    let spelt = paths::normal(&asked.to_string_lossy()).into_owned();
    if let Err(e) = std::fs::metadata(asked) {
        return Looked::Refused { state: presence::refused(&spelt, &e, computer), path: spelt };
    }
    let folder = paths::canonical(asked);
    if let Some(package) = oni_library::roots::package_holding(Path::new(&folder)) {
        return Looked::Package(paths::normal(&package.to_string_lossy()).into_owned());
    }
    Looked::Open { wide: computer.is_wide(&folder), folder }
}

impl Studio {
    /// The folder looked at off this thread, then opened, asked about or refused in words.
    pub fn open_asked(&mut self, asked: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let seen = cx.background_executor().spawn(async move { looked(&asked, &Computer::system()) });
        cx.spawn_in(window, async move |this, cx| {
            let seen = seen.await;
            let _ = this.update_in(cx, |this, window, cx| this.looked(seen, window, cx));
        })
        .detach();
    }

    fn looked(&mut self, seen: Looked, window: &mut Window, cx: &mut Context<Self>) {
        self.notice.set(match seen {
            Looked::Open { folder, wide: false } => return self.open_folder(Path::new(&folder), cx),
            Looked::Open { folder, wide: true } => return self.ask_wide(folder, window, cx),
            Looked::Refused { path, state: Presence::Offline(Away::Denied) } => Some(oni_i18n::tr!("Not opened: ONI has no access to {path}", path = named(&path))),
            Looked::Refused { path, .. } => Some(oni_i18n::tr!("Not found: {path}", path = named(&path))),
            Looked::Package(package) => Some(oni_i18n::tr!(
                "Not opened: “{name}” is another app's library, which keeps its photos inside. ONI changes nothing in it.",
                name = named(&paths::name(&package))
            )),
        });
        cx.notify();
    }

    /// A whole disk or the home, opened once a key says so: every folder on it is read.
    fn ask_wide(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
        let title = oni_i18n::tr!("Show Every Photo on “{name}”?", name = named(&Computer::system().name(&folder)));
        let message = tr("ONI reads every folder on it, which takes long on a full disk. A folder of scans inside it opens at once: pick one under it.");
        let answer = window.prompt(PromptLevel::Info, &title, Some(message), &[tr("Show Every Photo"), tr("Cancel")], cx);
        cx.spawn(async move |this, cx| {
            if answer.await == Ok(0) {
                let _ = this.update(cx, |this, cx| this.open_folder(Path::new(&folder), cx));
            }
        })
        .detach();
    }
}
