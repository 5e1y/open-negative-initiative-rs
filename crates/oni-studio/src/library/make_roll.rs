//! Make a Roll and Back to a Folder, as the folder menu's: the folder's roll marker written or taken away off the
//! interface thread, the column reading the folder again.

use crate::studio::Studio;
use gpui::Context;
use oni_i18n::tr;
use oni_library::{folders, paths};

impl Studio {
    /// The folder made a roll named after it, or a folder again; a refusal said with its cause.
    pub fn make_roll(&mut self, folder: String, make: bool, cx: &mut Context<Self>) {
        let busy = if make { tr("Make a Roll") } else { tr("Back to a Folder") };
        if self.busy_said(busy) {
            return cx.notify();
        }
        let film = make.then(|| oni_settings::Film::new(&paths::name(&folder)));
        let at = folder.clone();
        self.on_disk((busy.to_string(), vec![folder.clone()]), move || folders::set_roll(film.as_ref(), &at), move |this, set, _cx| match set {
            Err(e) => {
                let cause = oni_library::refusal::cause(&e);
                let said = match make {
                    true => oni_i18n::tr!("The folder could not be made a roll: {cause}.", cause = cause),
                    false => oni_i18n::tr!("The roll could not be made a folder again: {cause}.", cause = cause),
                };
                this.told_in(busy, said, None);
            }
            Ok(()) => {
                if let Some(nav) = this.gallery.sides.nav.as_mut() {
                    nav.model.list(&folder, true);
                }
                this.info_stale();
            }
        }, cx);
    }
}
