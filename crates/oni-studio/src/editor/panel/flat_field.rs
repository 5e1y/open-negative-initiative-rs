//! The editor's Flat-Field block over its sliders: the switch, the masks to choose among, the open photo
//! taken as a mask or a picture of the empty panel loaded, each laid on the photo as one step.

use crate::ds::self;
use crate::ds::text_field::{Committed, Field, Reverted};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, IntoElement, PathPromptOptions, SharedString, Window, div, prelude::*};
use crate::ds::theme::px;
use oni_engine::masks::{self, MaskLine};
use oni_engine::flat_fields;
use oni_core::Command;
use oni_i18n::tr;
use oni_params::Tab;
use oni_settings::frame::{FlatField, FlatFieldMask};
use std::path::{Path, PathBuf};

impl Studio {
    pub(crate) fn lay_photo_flat(&mut self, flat: FlatField, cx: &mut Context<Self>) {
        let mut next = self.settings().clone();
        next.flat_field = flat;
        self.command(Command::Write(Box::new(next)), cx);
    }

    /// The picture in `file` decoded off this thread and kept as a mask, then chosen on the photo still open.
    pub fn read_mask(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        let Some(engine) = self.renderer.engine.get().cloned().filter(|_| !self.prepare.digitised.taking) else { return };
        let (path, support) = (self.path().to_string(), self.support.clone());
        self.prepare.digitised.taking = true;
        cx.notify();
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("mask".into()).spawn(move || {
            drop(tx.send(flat_fields::load(&support, &file, |p| oni_engine::masks::picture(&engine, p))));
        });
        cx.spawn(async move |this, cx| {
            let Ok(read) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.prepare.digitised.taking = false;
                match read {
                    Ok(entry) if this.path() == path => this.lay_photo_flat(masks::chose(&this.settings().flat_field, MaskLine::Custom(entry.id)), cx),
                    Ok(_) => {}
                    Err(failure) => this.notice.set(Some(format!("{} {}", tr("No Mask Loaded"), tr(failure.message())))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Load…: a picture of the empty panel chosen in the system's panel.
    fn load_mask(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr("Load…").into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(file) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |this, cx| this.read_mask(file, cx));
        })
        .detach();
    }

    /// Rename: the chosen mask's name open to type in its row, its id kept.
    fn rename_mask(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let current = flat_fields::entries(&self.support).into_iter().find(|e| e.id == id).map(|e| e.name).unwrap_or_default();
        let field = cx.new(|cx| Field::new(&current, SharedString::from(tr("Mask name")), window, cx));
        let held = id.clone();
        cx.subscribe(&field, move |this, _f, Committed(text), cx| this.mask_renamed(&held, text.trim(), cx)).detach();
        cx.subscribe(&field, |this, _f, _: &Reverted, cx| {
            this.prepare.digitised.renaming = None;
            cx.notify();
        })
        .detach();
        window.focus(&gpui::Focusable::focus_handle(field.read(cx), cx), cx);
        self.prepare.digitised.renaming = Some((id, field));
        cx.notify();
    }

    /// The mask's new name in the list, every photo choosing it by its id unchanged.
    pub fn mask_renamed(&mut self, id: &str, name: &str, cx: &mut Context<Self>) {
        self.prepare.digitised.renaming = None;
        if !name.is_empty() {
            flat_fields::rename(&self.support, id, name);
        }
        cx.notify();
    }

    /// Folder: the masks' folder, made when absent, in the Finder.
    fn mask_folder(&self) {
        let folder = flat_fields::presets(&self.support);
        if std::fs::create_dir_all(&folder).is_ok() {
            oni_engine::system::reveal_all(&[folder]);
        }
    }

    /// The rows a block lays over its parameters that no parameter's module holds yet.
    pub fn block_rows(&self, tab: Tab, name: &str, cx: &Context<Self>) -> Vec<AnyElement> {
        if tab != Tab::Roll || name != "Flat-Field" || self.settings().mode.is_digital() {
            return Vec::new();
        }
        let flat = self.settings().flat_field.clone();
        let on = flat.mask != FlatFieldMask::None;
        let toggled = flat.clone();
        let switch = ds::segment("photo-flat-on", tr("Flat-field"), on)
            .on_click(cx.listener(move |this, _e, _w, cx| this.lay_photo_flat(masks::toggled(&toggled, !on), cx)));
        let mut rows = vec![div().flex().child(switch.flex_1()).into_any_element()];
        if on {
            let entries = flat_fields::entries(&self.support);
            let chosen = masks::chosen(&flat);
            // The mask renamed is the one chosen: its name is typed where the picker names it.
            let renamed = self.prepare.digitised.renaming.as_ref().filter(|(id, _)| MaskLine::Custom(id.clone()) == chosen).map(|(_, field)| field.clone());
            let mask = match renamed {
                Some(field) => field.into_any_element(),
                None => {
                    let options = masks::mask_options(&flat, &entries);
                    let title = options.into_iter().find(|(line, _)| *line == chosen).map_or_else(|| tr("None selected").to_string(), |(_, title)| title);
                    let picker = ds::menu::picker("photo-mask", ds::menu::Face::Field, title, true, self.popup_under("photo-mask"), true);
                    picker.on_click(cx.listener(|this, _e, _w, cx| this.mask_menu(cx))).into_any_element()
                }
            };
            let label = div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).child(tr("Mask").to_string());
            rows.push(div().flex().flex_col().gap(px(theme::SPACE_XS)).child(label).child(mask).into_any_element());
            if entries.is_empty() {
                let note = tr("No mask yet: take a frame of the empty light panel, shot on this rig.");
                rows.push(div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(note.to_string()).into_any_element());
            }
        }
        let busy = self.prepare.digitised.taking;
        let take = ds::segment("photo-flat-take", tr(if busy { "Setting…" } else { oni_i18n::marked("Use This Photo as Flat-Field") }), true)
            .flex_1()
            .on_click(cx.listener(|this, _e, _w, cx| this.read_mask(PathBuf::from(this.path()), cx)));
        let load = ds::segment("photo-flat-load", tr(if busy { oni_i18n::marked("Loading…") } else { "Load…" }), true)
            .on_click(cx.listener(|this, _e, _w, cx| this.load_mask(cx)))
            .px(px(theme::SPACE_SM));
        rows.push(div().flex().gap(px(theme::SPACE_XS)).child(take).child(load).into_any_element());
        let own = match masks::chosen(&flat) {
            MaskLine::Custom(id) if on => Some(id),
            _ => None,
        };
        let rename = own.map(|id| ds::segment("photo-flat-rename", tr("Rename"), true).flex_1().on_click(cx.listener(move |this, _e, window, cx| this.rename_mask(id.clone(), window, cx))));
        let folder = ds::segment("photo-flat-folder", tr("Folder"), true).flex_1().on_click(cx.listener(|this, _e, _w, _cx| this.mask_folder()));
        rows.push(div().flex().gap(px(theme::SPACE_XS)).children(rename).child(folder).into_any_element());
        if on && !self.flat_picked().is_empty() {
            let apply = ds::segment("photo-flat-apply", tr("Apply to Selection"), true);
            rows.push(apply.on_click(cx.listener(|this, _e, _w, cx| this.apply_flat(cx))).into_any_element());
        }
        rows
    }

    /// The gallery's selection but the open photo, which Apply to Selection writes the flat-field on.
    fn flat_picked(&self) -> Vec<String> {
        self.selected.iter().filter(|&&i| i != self.index).map(|&i| self.paths[i].clone()).collect()
    }

    /// The open photo's flat-field written on the rest of the selection as one step, off the interface thread.
    pub fn apply_flat(&mut self, cx: &mut Context<Self>) {
        let picked = self.flat_picked();
        self.store.defer_rewrites(true);
        self.store.apply_flat_field(&picked);
        self.store.defer_rewrites(false);
        self.parked_off(picked, cx);
    }

    /// A script's word on the open photo's flat-field: `on`, `off`, `take`, or a picture's path to load.
    pub fn photo_flat(&mut self, what: &str, cx: &mut Context<Self>) {
        match what {
            "on" | "off" => self.lay_photo_flat(masks::toggled(&self.settings().flat_field, what == "on"), cx),
            "take" => self.read_mask(PathBuf::from(self.path()), cx),
            file => self.read_mask(Path::new(file).to_path_buf(), cx),
        }
    }
}
