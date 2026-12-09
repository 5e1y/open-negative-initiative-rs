//! A library folder renamed from its menu: its name typed in its row, the folder renamed on the disk off the interface
//! thread, never over an item there, then the library, its column and the gallery following it.

use crate::field::{Committed, Field, Reverted};
use crate::studio::Studio;
use gpui::{AppContext, Context, SharedString, Window};
use oni_engine::platform::Platform;
use oni_i18n::tr;
use oni_library::history::Move;
use oni_library::{folders, paths, refusal, roll_folder};
use std::path::Path;

impl Studio {
    /// The folder's name open to type in its row; Escape leaves it as it is.
    pub fn rename_folder(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(nav) = self.sides.nav.as_mut() else { return };
        let field = cx.new(|cx| Field::new(&paths::name(&folder), SharedString::from(tr("Name")), window, cx));
        let asked = folder.clone();
        cx.subscribe(&field, move |this, _f, Committed(text), cx| this.folder_renamed(&asked, text, cx)).detach();
        cx.subscribe(&field, |this, _f, _: &Reverted, cx| this.folder_renamed("", "", cx)).detach();
        window.focus(&gpui::Focusable::focus_handle(field.read(cx), cx), cx);
        nav.renaming = Some((folder, field));
        cx.notify();
    }

    /// New Folder Inside: the folder made off the interface thread, its name open to type in its row.
    pub fn new_folder(&mut self, inside: String, window: &mut Window, cx: &mut Context<Self>) {
        let (tx, rx) = futures::channel::oneshot::channel();
        let at = inside.clone();
        let _ = std::thread::Builder::new().name("new folder".into()).spawn(move || drop(tx.send(folders::made_inside(&at))));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(made) = rx.await else { return };
            let _ = this.update_in(cx, |this, window, cx| match made {
                Ok(made) => {
                    this.nav_made(&made);
                    this.rename_folder(made, window, cx);
                }
                Err(e) => {
                    let (folder, cause) = (paths::name(&inside), refusal::cause(&e));
                    this.notice = Some(oni_i18n::tr!("The folder could not be made inside “{folder}”: {cause}.", folder = folder, cause = cause));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The name committed for `from`: an empty or unchanged one, or one a disk refuses, renames nothing.
    pub fn folder_renamed(&mut self, from: &str, typed: &str, cx: &mut Context<Self>) {
        if let Some(nav) = self.sides.nav.as_mut() {
            nav.renaming = None;
        }
        cx.notify();
        let name = typed.trim();
        if from.is_empty() || name.is_empty() || name == paths::name(from) || self.prepare.progress.is_some() || self.exporting.is_some() {
            return;
        }
        // A separator would move the folder rather than name it, a leading dot would hide it.
        if let Some(why) = oni_library::names::refused(name, Platform::THIS) {
            self.notice = Some(why);
            return;
        }
        if let Some(e) = self.store.flush() {
            self.notice = Some(oni_i18n::tr!("The folder was not renamed, as the open photo's settings could not be saved: {error}", error = e));
            return;
        }
        if self.paths.iter().any(|p| paths::holds(from, p)) {
            self.back(cx);
        }
        let (old, new) = (from.to_string(), paths::join(&paths::parent(from), name));
        let (at, to, named) = (old.clone(), new.clone(), name.to_string());
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("renaming a folder".into()).spawn(move || {
            // Every sidecar write posted under the folder lands before it moves, none while it moves.
            oni_settings::sidecar::pending::settle_under(&[Path::new(&at)]);
            let held = oni_settings::sidecar::held::hold_under(Path::new(&at));
            let renamed = roll_folder::rename_folder(&at, &to);
            drop(held);
            if renamed.is_ok()
                && let Some(mut film) = folders::roll(&to)
            {
                film.name = named;
                let _ = folders::set_roll(Some(&film), &to);
            }
            drop(tx.send(renamed));
        });
        cx.spawn(async move |this, cx| {
            let Ok(renamed) = rx.await else { return };
            let _ = this.update(cx, |this, cx| match renamed {
                Err(e) => this.notice = Some(refusal::rename_refused(&e, Platform::THIS)),
                Ok(()) => {
                    this.notice = this.nav_followed(&old, &new);
                    this.store.forget_measured();
                    this.follow(&[Move { from: old.clone(), to: new.clone() }], cx);
                }
            });
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }
}
