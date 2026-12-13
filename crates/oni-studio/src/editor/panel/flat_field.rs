//! The editor's Flat-Field block over its sliders: the switch and the key showing Amount and Colour, the mask chosen,
//! the open photo taken as a mask or a picture of the empty panel loaded, each laid on the photo as one step.

use crate::ds::text_field::{Committed, Field, Reverted};
use crate::ds::theme::{self, px};
use crate::ds::{self, tip::Told};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, IntoElement, PathPromptOptions, SharedString, Window, div, prelude::*};
use oni_core::{Command, Each};
use oni_engine::flat_fields;
use oni_engine::masks::{self, MaskLine};
use oni_i18n::tr;
use oni_params::Tab;
use oni_settings::PipelineSettings;
use oni_settings::frame::{FlatField, FlatFieldMask};
use std::path::{Path, PathBuf};

/// Where a mask read lands: on the open photo at its path, or on the roll Prepare measures, with the photo taken as
/// its mask when one was.
pub enum Onto {
    Photo(String),
    Roll(Option<String>),
}

impl Studio {
    /// `edit` laid on the flat-field of every photo shown, each from its own.
    pub(crate) fn lay_photo_flat(&mut self, edit: impl Fn(&FlatField) -> FlatField + Send + Sync + 'static, cx: &mut Context<Self>) {
        let each = Each::new(move |_, s| PipelineSettings { flat_field: edit(&s.flat_field), ..s.clone() });
        self.command(Command::Each(each), cx);
    }

    /// The flat-field the mask's picker shows: the roll's while Prepare's column holds it, else the photos open's, none
    /// chosen while they choose different masks.
    pub fn mask_shown(&self) -> FlatField {
        if !self.editing {
            return self.flat();
        }
        let lives = self.store.lives();
        match self.masks_apart() {
            false => lives[0].flat_field.clone(),
            true => FlatField::default(),
        }
    }

    /// Whether the photos open choose different masks, which their picker shows Mixed.
    fn masks_apart(&self) -> bool {
        oni_params::shown::shared(self.store.lives().into_iter().map(|s| masks::chosen(&s.flat_field))).is_none()
    }

    /// The picker the masks' menu drops from.
    pub fn mask_picker(&self) -> &'static str {
        if self.editing { "photo-mask" } else { "flat-mask" }
    }

    /// A mask chosen in its menu, on what its picker shows.
    pub fn mask_chosen(&mut self, line: MaskLine, cx: &mut Context<Self>) {
        match self.editing {
            true => self.lay_photo_flat(move |f| masks::chose(f, line.clone()), cx),
            false => self.lay_flat(masks::chose(&self.flat(), line), cx),
        }
    }

    /// The picture in `file` decoded off this thread and kept as a mask, then chosen where `onto` says.
    pub fn read_mask(&mut self, file: PathBuf, onto: Onto, cx: &mut Context<Self>) {
        let d = &self.prepare.digitised;
        let Some(engine) = self.renderer.engine.get().cloned().filter(|_| !d.taking && !d.loading) else { return };
        let support = self.support.clone();
        // A photo taken sets the mask; a file chosen in the system's panel loads one.
        let taken = matches!(onto, Onto::Roll(Some(_))) || matches!(&onto, Onto::Photo(p) if Path::new(p) == file);
        match taken {
            true => self.prepare.digitised.taking = true,
            false => self.prepare.digitised.loading = true,
        }
        cx.notify();
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("mask".into()).spawn(move || {
            drop(tx.send(flat_fields::load(&support, &file, |p| oni_engine::masks::picture(&engine, p))));
        });
        cx.spawn(async move |this, cx| {
            let Ok(read) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                (this.prepare.digitised.taking, this.prepare.digitised.loading) = (false, false);
                match (read, onto) {
                    (Ok(entry), Onto::Photo(path)) if this.path() == path => {
                        this.lay_photo_flat(move |f| masks::chose(f, MaskLine::Custom(entry.id.clone())), cx)
                    }
                    (Ok(_), Onto::Photo(_)) => {}
                    (Ok(entry), Onto::Roll(frame)) => {
                        let flat = masks::chose(&this.flat(), MaskLine::Custom(entry.id));
                        if frame.is_some() {
                            this.prepare.digitised.mask_frame = frame;
                        }
                        this.lay_flat(FlatField { amount: FlatField::default().amount, ..flat }, cx);
                    }
                    (Err(failure), _) => this.notice.tell(tr(if taken { oni_i18n::marked("No Mask Set") } else { oni_i18n::marked("No Mask Loaded") }), tr(failure.message())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Load…: a picture of the empty panel chosen in the system's panel, for the roll or the open photo.
    pub(crate) fn load_mask(&mut self, roll: bool, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr("Load…").into()) });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let Some(file) = paths.into_iter().next() else { return };
            let _ = this.update(cx, |this, cx| {
                let onto = if roll { Onto::Roll(None) } else { Onto::Photo(this.path().to_string()) };
                this.read_mask(file, onto, cx)
            });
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

    /// Mask: its picker naming the mask `flat` chooses, its name typed there while renamed; a note while none is kept.
    pub(crate) fn mask_field(&self, id: &'static str, flat: &FlatField, mixed: bool, cx: &Context<Self>) -> Div {
        let entries = flat_fields::entries(&self.support);
        let chosen = masks::chosen(flat);
        let renamed = self.prepare.digitised.renaming.as_ref().filter(|(id, _)| MaskLine::Custom(id.clone()) == chosen).map(|(_, field)| field.clone());
        let mask = match renamed {
            Some(field) => field.into_any_element(),
            None => {
                let options = masks::mask_options(flat, &entries);
                let found = options.into_iter().find(|(line, _)| *line == chosen).map(|(_, title)| title);
                let title = found.filter(|_| !mixed).unwrap_or_else(|| tr(if mixed { oni_i18n::marked("Mixed") } else { oni_i18n::marked("None selected") }).to_string());
                let picker = ds::menu::picker(id, ds::menu::Face::Field, title, true, self.popup_under(id), !self.prepare.busy());
                picker.on_click(cx.listener(|this, _e, _w, cx| this.mask_menu(cx))).into_any_element()
            }
        };
        let note = entries.is_empty().then(|| ds::note(tr("No mask yet: take a frame of the empty light panel, shot on this rig."), false));
        div().flex().flex_col().gap(px(theme::SPACE_SM)).child(ds::field(tr("Mask"), mask, "")).children(note)
    }

    /// The rows a block lays over its parameters that no parameter's module holds yet.
    pub fn block_rows(&self, tab: Tab, name: &str, cx: &Context<Self>) -> Vec<AnyElement> {
        if tab != Tab::Roll || name != "Flat-Field" {
            return Vec::new();
        }
        let d = &self.prepare.digitised;
        let flat = self.mask_shown();
        // Photos apart show the switch between its ends; a press turns every one on.
        let on = oni_params::shown::shared(self.store.lives().into_iter().map(|s| s.flat_field.mask != FlatFieldMask::None));
        let next = on != Some(true);
        let switch = ds::switch("photo-flat-on", tr("Flat-field"), on).on_click(cx.listener(move |this, _e, _w, cx| this.lay_photo_flat(move |f| masks::toggled(f, next), cx)));
        let words = if d.photo_options { tr("Hide Amount and Colour") } else { tr("Show Amount and Colour") };
        let options = ds::mini("photo-flat-options", Some("sliders-horizontal"), None, true).told(words).on_click(cx.listener(|this, _e, _w, cx| {
            this.prepare.digitised.photo_options = !this.prepare.digitised.photo_options;
            cx.notify();
        }));
        let mut rows = vec![div().flex().items_center().justify_between().child(switch).child(options).into_any_element()];
        if on != Some(false) {
            rows.push(self.mask_field("photo-mask", &flat, self.masks_apart(), cx).into_any_element());
        }
        let label = if d.taking { tr("Setting…") } else { tr("Use This Photo as Flat-Field") };
        // A mask is one photo's picture: photos open together give none.
        let (alone, free) = (!self.together(), !d.taking && !d.loading);
        let take = ds::flat("photo-flat-take", None, label, false, free && alone).w_full();
        let take = take.when(!alone, |k| k.told(tr("Select one photo to use it as the flat-field")));
        rows.push(take.when(free && alone, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.photo_flat("take", cx)))).into_any_element());
        rows
    }

    /// Whether a block's sliders wait under its options key: the Flat-Field's Amount and Colour while it is shut.
    pub fn block_tucked(&self, tab: Tab, name: &str) -> bool {
        tab == Tab::Roll && name == "Flat-Field" && !self.prepare.digitised.photo_options
    }

    /// The rows a block lays under its parameters: the Flat-Field's masks, its options open.
    pub fn block_foot(&self, tab: Tab, name: &str, cx: &Context<Self>) -> Vec<AnyElement> {
        if tab != Tab::Roll || name != "Flat-Field" || self.block_tucked(tab, name) {
            return Vec::new();
        }
        let d = &self.prepare.digitised;
        let flat = self.mask_shown();
        let (on, free) = (flat.mask != FlatFieldMask::None, !d.taking && !d.loading);
        let label = if d.loading { tr("Loading…") } else { tr("Load…") };
        let load = ds::flat("photo-flat-load", None, label, false, free).when(free, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.load_mask(false, cx))));
        let own = match masks::chosen(&flat) {
            MaskLine::Custom(id) if on => Some(id),
            _ => None,
        };
        let rename = ds::flat("photo-flat-rename", None, tr("Rename"), false, own.is_some());
        let rename = rename.on_click(cx.listener(move |this, _e, window, cx| own.clone().into_iter().for_each(|id| this.rename_mask(id, window, cx))));
        let folder = ds::flat("photo-flat-folder", None, tr("Folder"), false, true).on_click(cx.listener(|this, _e, _w, _cx| this.mask_folder()));
        vec![ds::button_group([load, rename, folder]).into_any_element()]
    }

    /// A script's word on the open photo's flat-field: `on`, `off`, `options`, `take`, or a picture's path to load.
    pub fn photo_flat(&mut self, what: &str, cx: &mut Context<Self>) {
        let path = self.path().to_string();
        match what {
            "on" | "off" => {
                let on = what == "on";
                self.lay_photo_flat(move |f| masks::toggled(f, on), cx)
            }
            "options" => self.prepare.digitised.photo_options = !self.prepare.digitised.photo_options,
            "take" => self.read_mask(PathBuf::from(&path), Onto::Photo(path), cx),
            file => self.read_mask(Path::new(file).to_path_buf(), Onto::Photo(path), cx),
        }
        cx.notify();
    }
}
