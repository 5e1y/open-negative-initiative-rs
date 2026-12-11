//! Make a Roll and Back to a Folder, as the folder menu's: the folder's roll marker written or taken away off the
//! interface thread, the column reading the folder again.

use crate::studio::Studio;
use gpui::Context;
use oni_i18n::tr;
use oni_library::{folders, paths};

impl Studio {
    /// The folder made a roll named after it, or a folder again; a refusal said with its cause.
    pub fn make_roll(&mut self, folder: String, make: bool, cx: &mut Context<Self>) {
        if self.busy_said() {
            return cx.notify();
        }
        let film = make.then(|| oni_settings::Film::new(&paths::name(&folder)));
        self.disk_busy = Some(if make { tr("Make a Roll") } else { tr("Back to a Folder") }.to_string());
        let (tx, rx) = futures::channel::oneshot::channel();
        let at = folder.clone();
        let _ = std::thread::Builder::new().name("marking a roll".into()).spawn(move || drop(tx.send(folders::set_roll(film.as_ref(), &at))));
        cx.spawn(async move |this, cx| {
            let Ok(set) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.disk_busy = None;
                match set {
                    Err(e) => {
                        let cause = oni_library::refusal::cause(&e);
                        this.notice = Some(match make {
                            true => oni_i18n::tr!("The folder could not be made a roll: {cause}.", cause = cause),
                            false => oni_i18n::tr!("The roll could not be made a folder again: {cause}.", cause = cause),
                        });
                    }
                    Ok(()) => {
                        if let Some(nav) = this.gallery.sides.nav.as_mut() {
                            nav.model.list(&folder, true);
                        }
                        this.info_stale();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
