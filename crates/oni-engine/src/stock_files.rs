//! The person's stock and paper files in the support folder's `Stocks`, read before any photo renders and then watched:
//! a burst of changes is read off the interface thread and handed to it, which puts its catalogue in use.

use crate::stocks::FOLDER;
use crate::timing;
use notify::{RecursiveMode, Watcher};
use oni_i18n::tr;
use oni_pipeline::stocks::{Loader, Reloaded, Told};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

/// How long the folder stays quiet before it is read again: a file saved in several writes is read once, whole.
const QUIET: Duration = Duration::from_millis(250);

/// FSEvents on the Mac; polling on Windows, where a watch holds its folder open and the folder can then not be renamed.
#[cfg(target_os = "macos")]
type Backend = notify::FsEventWatcher;
#[cfg(windows)]
type Backend = notify::PollWatcher;
#[cfg(not(any(target_os = "macos", windows)))]
type Backend = notify::RecommendedWatcher;

/// Windows' polling interval: a saved file is seen within it.
const POLL: Duration = Duration::from_secs(1);

enum Order {
    Changed,
    Stop,
}

/// The watching thread's handle; dropping it ends the thread and the watch.
pub struct Watching {
    orders: Sender<Order>,
}

impl Drop for Watching {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::Stop);
    }
}

/// The folder read and its catalogue put in use, then watched, each catalogue read again handed to `changed` on the
/// watching thread; with what the first read refused.
pub fn start(support: &Path, changed: impl Fn(Reloaded) + Send + 'static) -> (Watching, Vec<Told>) {
    let folder = support.join(FOLDER);
    let _ = std::fs::create_dir_all(&folder);
    let mut loader = Loader::new(folder.clone());
    let mut refused = Vec::new();
    if let Some(first) = loader.reload() {
        timing::line(&format!("stock files read: {}", counted(&first)));
        oni_settings::stocks::install(first.catalogue);
        refused = first.refused;
    }
    let (orders, inbox) = mpsc::channel::<Order>();
    let events = orders.clone();
    let _ = std::thread::Builder::new().name("stock files".into()).spawn(move || {
        let mut watcher = Backend::new(
            move |_: notify::Result<notify::Event>| {
                let _ = events.send(Order::Changed);
            },
            notify::Config::default().with_poll_interval(POLL),
        )
        .ok();
        if let Some(w) = watcher.as_mut()
            && let Err(e) = w.watch(&folder, RecursiveMode::NonRecursive)
        {
            timing::line(&format!("stock files: the folder is not watched ({e})"));
        }
        loop {
            match inbox.recv() {
                Ok(Order::Changed) => {}
                Ok(Order::Stop) | Err(_) => return,
            }
            loop {
                match inbox.recv_timeout(QUIET) {
                    Ok(Order::Changed) => {}
                    Ok(Order::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => break,
                }
            }
            if let Some(reloaded) = loader.reload() {
                timing::line(&format!("stock files read again: {}", counted(&reloaded)));
                changed(reloaded);
            }
        }
    });
    (Watching { orders }, refused)
}

/// The catalogue's counts, for the log: no file is named there.
fn counted(r: &Reloaded) -> String {
    format!("{} stocks, {} papers", r.catalogue.films().len(), r.catalogue.papers().len())
}

/// What a file refused is told as, its name marked so the log masks it.
pub fn told(told: &Told) -> String {
    let (name, why) = (&told.refusal.name, &told.refusal.reason);
    if told.earlier_kept {
        oni_i18n::tr!("{file} is not used as it stands, its last version that read stays in use: {why}", file = oni_i18n::named(name), why = why)
    } else {
        oni_i18n::tr!("{file} is not used: {why}", file = oni_i18n::named(name), why = why)
    }
}

/// The title a refusal is told under.
pub fn title() -> String {
    tr("Stock files").to_string()
}
