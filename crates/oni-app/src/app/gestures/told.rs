//! What a gesture could not do or did only in part, in one notice over every surface; a success
//! speaks only to offer its Undo, with what a paste on the roll rewrote, or where a located folder went.

use super::*;
use crate::Told;
use oni_library::absence::{self, Absence};
use oni_library::{paths, refusal};

/// What a notice's key opens: the Roll tab, after a stock fell back on its type's generic one, or the scan's sheet, as a
/// scan that went on behind the app ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Opens {
    RollSettings,
    Scan,
}

impl Ctl {
    pub(in crate::app) fn wire_told(me: &Rc<Self>, window: &crate::MainWindow) {
        let p = me.clone();
        window.global::<Told>().on_acted(move || p.told_acted());
        let p = me.clone();
        window.global::<Told>().on_closed(move || p.told_closed());
        let told = window.global::<Told>();
        told.set_tag(crate::app::help::MADE_WITH.into());
        let w = window.as_weak();
        told.on_copy_tag(move || {
            system::set_text(crate::app::help::MADE_WITH);
            if let Some(w) = w.upgrade() {
                w.global::<Told>().set_copied(true);
            }
        });
        told.on_instagram(|| system::open_url(crate::app::help::INSTAGRAM));
        let p = me.clone();
        told.on_hide_invite(move || {
            p.remember(crate::preferences::EXPORT_INVITE_HIDDEN, true.into());
            if let Some(w) = p.window() {
                w.global::<Told>().set_invite(false);
            }
            p.publish_settings();
        });
    }

    /// The notice titled with the gesture, as Swift's `reportFailure(_:as:)`; one shown gives way to it.
    pub(in crate::app) fn told(&self, title: &str, message: &str) {
        self.told_with(title, message, None);
    }

    /// The notice, with a Show in Finder key on `folder` when what could not move was left there.
    pub(in crate::app) fn told_with(&self, title: &str, message: &str, folder: Option<String>) {
        crate::timing::shown(title, message);
        let Some(w) = self.window() else { return };
        let key = if folder.is_some() { crate::app::navigator::reveal_word() } else { "" };
        {
            let mut s = self.state.borrow_mut();
            s.org.told_folder = folder;
            s.org.told_step = None;
            s.org.told_opens = None;
            s.nav.unstarred = None;
        }
        let t = w.global::<Told>();
        t.set_title(oni_i18n::spoken(title).into());
        t.set_message(oni_i18n::spoken(message).into());
        t.set_action(key.into());
        t.set_invite(false);
        t.set_copied(false);
        t.set_serial(t.get_serial().wrapping_add(1));
        t.set_shown(true);
    }

    /// The notice saying a favourite went, its key starring it again.
    pub(in crate::app) fn told_undo(&self, title: &str, message: &str, favourite: &str) {
        self.told(title, message);
        self.state.borrow_mut().nav.unstarred = Some(favourite.to_owned());
        if let Some(w) = self.window() {
            w.global::<Told>().set_action(tr("Undo").into());
        }
    }

    /// The notice saying a gesture's step landed, its key walking that very step back while it is the
    /// last, told by its mark: two steps may share a name and name no photo, as two project gestures do.
    pub(in crate::app) fn told_step(&self, title: &str, message: &str) {
        self.told(title, message);
        let step = {
            let mut s = self.state.borrow_mut();
            let store = &mut s.store;
            store.history().undo_mark()
        };
        self.state.borrow_mut().org.told_step = step;
        if let Some(w) = self.window() {
            w.global::<Told>().set_action(tr("Undo").into());
        }
    }

    /// The notice saying how a scan that went on behind the app ended, its key opening the scan's sheet.
    pub(in crate::app) fn told_scan(&self, title: &str, message: &str) {
        self.told(title, message);
        self.state.borrow_mut().org.told_opens = Some(Opens::Scan);
        if let Some(w) = self.window() {
            w.global::<Told>().set_action(tr("Open Scan Film").into());
        }
    }

    fn told_acted(self: &Rc<Self>) {
        let (folder, unstarred, step, opens) = {
            let mut s = self.state.borrow_mut();
            (s.org.told_folder.take(), s.nav.unstarred.take(), s.org.told_step.take(), s.org.told_opens.take())
        };
        self.told_closed();
        match opens {
            Some(Opens::RollSettings) => self.open_roll_settings(),
            Some(Opens::Scan) => self.scan_film(),
            None => {}
        }
        if let Some(folder) = folder {
            self.reveal_folder(&folder);
        }
        if let Some(favourite) = unstarred {
            self.star(&favourite);
        }
        if let Some(mark) = step {
            // A step taken since stands on top: Undo here would walk back that one instead.
            let last = self.state.borrow_mut().store.history().undo_mark() == Some(mark);
            if last {
                self.history_step(true);
            }
        }
    }

    pub(in crate::app) fn told_closed(&self) {
        {
            let mut s = self.state.borrow_mut();
            s.org.told_folder = None;
            s.org.told_step = None;
            s.org.told_opens = None;
            s.nav.unstarred = None;
        }
        if let Some(w) = self.window() {
            w.global::<Told>().set_shown(false);
        }
    }

    /// The editor's Roll tab, the blocks naming the roll's type and stock unfolded, the others as the hand left them: a
    /// block laid as the tab opens reads its fold, one laid before hears the count.
    fn open_roll_settings(self: &Rc<Self>) {
        let Some(w) = self.window() else { return };
        if w.global::<crate::App>().get_gallery() {
            return;
        }
        for title in [tr("Film Type"), tr("Film Stock")] {
            self.remember(&format!("{}{title}", crate::app::folds::PREFIX), "open".into());
        }
        let panel = w.global::<crate::PanelState>();
        panel.set_tab(crate::PanelTab::Roll);
        self.tab_opened(crate::PanelTab::Roll);
        panel.set_roll_unfolded(panel.get_roll_unfolded().wrapping_add(1));
    }

    /// Show in Finder on a folder, looked at off this thread: one gone shows the nearest folder still
    /// there, one on a disk away or refused says why.
    pub(in crate::app) fn reveal_folder(&self, folder: &str) {
        let (folder, computer) = (folder.to_owned(), self.state.borrow().nav.computer.clone());
        let _ = std::thread::Builder::new().name("revealing".into()).spawn(move || {
            let refused = match std::fs::metadata(&folder) {
                Ok(_) => return system::reveal(Path::new(&folder)),
                Err(e) => e,
            };
            let name = paths::name(&folder);
            let said = match absence::refusal(&computer, &folder, &refused) {
                Absence::Gone => {
                    system::reveal(Path::new(&absence::nearest_folder(&folder)));
                    tr!("“{name}” is no longer here: the nearest folder still there is shown.", name = name)
                }
                Absence::Unplugged { volume } => tr!("“{name}” cannot be shown: its disk “{volume}” is not connected.", name = name, volume = volume),
                Absence::Denied => tr!("“{name}” cannot be shown: ONI has no access to it.", name = name),
                Absence::Empty | Absence::Unreadable(_) => tr!("“{name}” cannot be shown: {cause}.", name = name, cause = refusal::cause(&refused)),
            };
            with_shell(move |c| c.told(crate::app::navigator::reveal_word(), &said));
        });
    }
}

