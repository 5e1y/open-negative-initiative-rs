//! The editor's Flat-Field block over its sliders, as the app's: the switch, the masks to choose among, the open photo
//! taken as a mask or a picture of the empty panel loaded, each laid on the photo as one step.

use crate::prepare_flat::segment;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, IntoElement, PathPromptOptions, SharedString, div, prelude::*, px};
use oni_app::app::roll_tab::{self, MaskLine};
use oni_engine::flat_fields;
use oni_core::Command;
use oni_i18n::tr;
use oni_params::Tab;
use oni_settings::frame::{FlatField, FlatFieldMask};
use std::path::{Path, PathBuf};

impl Studio {
    fn lay_photo_flat(&mut self, flat: FlatField, cx: &mut Context<Self>) {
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
            drop(tx.send(flat_fields::load(&support, &file, |p| oni_app::app::masks::picture(&engine, p))));
        });
        cx.spawn(async move |this, cx| {
            let Ok(read) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.prepare.digitised.taking = false;
                match read {
                    Ok(entry) if this.path() == path => this.lay_photo_flat(roll_tab::chose(&this.settings().flat_field, MaskLine::Custom(entry.id)), cx),
                    Ok(_) => {}
                    Err(failure) => this.notice = Some(format!("{} {}", tr("No Mask Loaded"), tr(failure.message()))),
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

    /// The rows a block lays over its parameters that no parameter's module holds yet.
    pub fn block_rows(&self, tab: Tab, name: &str, cx: &Context<Self>) -> Vec<AnyElement> {
        if tab != Tab::Roll || name != "Flat-Field" || self.settings().mode.is_digital() {
            return Vec::new();
        }
        let flat = self.settings().flat_field.clone();
        let on = flat.mask != FlatFieldMask::None;
        let toggled = flat.clone();
        let switch = segment("photo-flat-on".into(), tr("Flat-field").to_string(), on)
            .on_click(cx.listener(move |this, _e, _w, cx| this.lay_photo_flat(roll_tab::toggled(&toggled, !on), cx)));
        let mut rows = vec![div().flex().child(switch.flex_1()).into_any_element()];
        if on {
            let entries = flat_fields::entries(&self.support);
            let chosen = roll_tab::chosen(&flat);
            for (i, (line, title)) in roll_tab::mask_options(&flat, &entries).into_iter().enumerate() {
                let (from, lit) = (flat.clone(), line == chosen);
                let row = segment(SharedString::from(format!("photo-mask-{i}")), title, lit).justify_start().px(px(theme::SPACE_SM));
                rows.push(row.on_click(cx.listener(move |this, _e, _w, cx| this.lay_photo_flat(roll_tab::chose(&from, line.clone()), cx))).into_any_element());
            }
            if entries.is_empty() {
                let note = tr("No mask yet: take a frame of the empty light panel, shot on this rig.");
                rows.push(div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(note.to_string()).into_any_element());
            }
        }
        let busy = self.prepare.digitised.taking;
        let take = segment("photo-flat-take".into(), tr(if busy { "Setting…" } else { "Use This Photo as Flat-Field" }).to_string(), true)
            .flex_1()
            .on_click(cx.listener(|this, _e, _w, cx| this.read_mask(PathBuf::from(this.path()), cx)));
        let load = segment("photo-flat-load".into(), tr(if busy { "Loading…" } else { "Load…" }).to_string(), true)
            .on_click(cx.listener(|this, _e, _w, cx| this.load_mask(cx)))
            .px(px(theme::SPACE_SM));
        rows.push(div().flex().gap(px(theme::SPACE_XS)).child(take).child(load).into_any_element());
        if on && !self.flat_picked().is_empty() {
            let apply = segment("photo-flat-apply".into(), tr("Apply to Selection").to_string(), true);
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
        self.parked_off(cx);
    }

    /// A script's word on the open photo's flat-field: `on`, `off`, `take`, or a picture's path to load.
    pub fn photo_flat(&mut self, what: &str, cx: &mut Context<Self>) {
        match what {
            "on" | "off" => self.lay_photo_flat(roll_tab::toggled(&self.settings().flat_field, what == "on"), cx),
            "take" => self.read_mask(PathBuf::from(self.path()), cx),
            file => self.read_mask(Path::new(file).to_path_buf(), cx),
        }
    }
}
