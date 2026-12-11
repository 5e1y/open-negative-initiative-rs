//! A library folder renamed from its menu: its name typed in its row, the folder renamed on the disk off the interface
//! thread, never over an item there, then the library, its column and the gallery following it.

use crate::ds::text_field::{Committed, Field, Reverted};
use crate::studio::Studio;
use gpui::{AppContext, Context, SharedString, Window};
use oni_engine::platform::Platform;
use oni_i18n::tr;
use oni_library::history::Move;
use oni_library::{folders, paths, refusal, roll_folder};
use std::path::Path;

impl Studio {
    /// The folder's name open to type in its row: Enter or a press elsewhere names it, Escape leaves it as it is.
    pub fn rename_folder(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.gallery.sides.nav.is_none() {
            return;
        }
        // The row typed in stands in the Archive's tab, which a field must be drawn in to hold the focus.
        self.projects.tab = false;
        let field = cx.new(|cx| Field::new(&paths::name(&folder), SharedString::from(tr("Name")), window, cx));
        let (asked, left) = (folder.clone(), folder.clone());
        cx.subscribe(&field, move |this, _f, Committed(text), cx| this.folder_renamed(&asked, text, cx)).detach();
        cx.subscribe(&field, |this, _f, _: &Reverted, cx| this.folder_renamed("", "", cx)).detach();
        let focus = gpui::Focusable::focus_handle(field.read(cx), cx);
        let typed = field.clone();
        cx.on_focus_out(&focus, window, move |this, _e, _w, cx| {
            let text = typed.read(cx).text().to_string();
            this.folder_renamed(&left, &text, cx);
        })
        .detach();
        window.focus(&focus, cx);
        if let Some(nav) = self.gallery.sides.nav.as_mut() {
            nav.renaming = Some((folder, field));
        }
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

    /// The name committed for `from` while its row is open, once: an empty or unchanged one, or one a disk refuses,
    /// renames nothing; another gesture on the disk under way refuses it, said so.
    pub fn folder_renamed(&mut self, from: &str, typed: &str, cx: &mut Context<Self>) {
        let open = self.gallery.sides.nav.as_mut().and_then(|n| n.renaming.take()).map(|(p, _)| p);
        cx.notify();
        let name = typed.trim();
        if open.as_deref() != Some(from) || name.is_empty() || name == paths::name(from) || self.busy_said() {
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
        self.disk_busy = Some(tr("Rename").to_string());
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("renaming a folder".into()).spawn(move || {
            // Every sidecar write posted under the folder lands before it moves, none while it moves.
            oni_settings::sidecar::pending::settle_under(&[Path::new(&at)]);
            let _held = oni_settings::sidecar::held::hold_under(Path::new(&at));
            let renamed = roll_folder::rename_folder(&at, &to);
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
            let _ = this.update(cx, |this, cx| {
                this.disk_busy = None;
                match renamed {
                    Err(e) => this.notice = Some(refusal::rename_refused(&e, Platform::THIS)),
                    Ok(()) => {
                        let moves = [Move { from: old.clone(), to: new.clone() }];
                        this.notice = this.nav_followed(&old, &new);
                        // A move made outside the history: its steps follow, so an undo reaches the files where they are.
                        this.store.follow_history(&moves);
                        this.store.forget_measured();
                        this.follow(&moves, cx);
                    }
                }
            });
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }
}
