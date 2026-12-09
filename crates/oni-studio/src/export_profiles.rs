//! The export's Custom space, as the app's: an installed RGB printer profile chosen, the last one kept for the next
//! time, files loaded into the person's profiles; the canvas proofs in it as the file is written, its colours alone
//! where asked.

use crate::ds::self;
use crate::settings::switch;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, FontWeight, PathPromptOptions, SharedString, Window, div, prelude::*};
use crate::theme::px;
use oni_engine::export_card::{LAST_PROFILE, PROOF_COLOUR_ONLY, user_profiles};
use oni_engine::export::{import_report, listed_profiles, profile_titles};
use oni_engine::preferences::Preferences;
use oni_colour::{OutputProfile, Space};
use oni_i18n::tr;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The profiles installed, once walked, and Custom asked with none to land on.
#[derive(Default)]
pub struct Profiles {
    listed: Option<Vec<OutputProfile>>,
    walking: bool,
    pub pending: bool,
}

impl Studio {
    /// The profiles installed, walked once off the interface thread, ColorSync's included, as the app walks them.
    pub fn list_profiles(&mut self, cx: &mut Context<Self>) {
        if self.export_sheet.profiles.walking {
            return;
        }
        self.export_sheet.profiles.walking = true;
        let folder = user_profiles(&self.support);
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::spawn(move || drop(tx.send(OutputProfile::installed(&OutputProfile::roots(&folder), true))));
        cx.spawn(async move |this, cx| {
            let listed = rx.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.export_sheet.profiles.listed = Some(listed);
                cx.notify();
            });
        })
        .detach();
    }

    /// The profiles walked again, as one was installed or removed.
    pub fn relist_profiles(&mut self, cx: &mut Context<Self>) {
        self.export_sheet.profiles.walking = false;
        self.list_profiles(cx);
    }

    /// Custom: the last profile chosen, else the first usable one installed, else none until one is chosen or loaded.
    pub fn pick_custom(&mut self, cx: &mut Context<Self>) {
        let last = Preferences::load(&self.support).string(LAST_PROFILE).map(str::to_string);
        let last = last.filter(|p| OutputProfile::is_printer_at(Path::new(p))).map(OutputProfile::new);
        let first = || self.export_sheet.profiles.listed.iter().flatten().find(|p| p.is_usable()).cloned();
        match last.or_else(first) {
            Some(p) => self.choose_profile(p, cx),
            None => {
                self.export_sheet.profiles.pending = true;
                cx.notify();
            }
        }
    }

    pub fn choose_profile(&mut self, p: OutputProfile, cx: &mut Context<Self>) {
        let _ = Preferences::load(&self.support).set(LAST_PROFILE, Value::from(p.path.clone()));
        self.export_sheet.profiles.pending = false;
        let mut s = self.export_kept();
        s.set_space(Space::Profile(p));
        self.export_saved(s, cx);
    }

    /// The profiles the list shows: the installed ones, the chosen one first when it is not among them.
    fn shown_profiles(&self) -> Vec<OutputProfile> {
        let installed = self.export_sheet.profiles.listed.clone().unwrap_or_default();
        match self.export_kept().space() {
            Space::Profile(chosen) => listed_profiles(&installed, chosen),
            _ => installed,
        }
    }

    pub fn pick_profile(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(p) = self.shown_profiles().into_iter().nth(i) {
            self.choose_profile(p, cx);
        }
    }

    /// The canvas proofed on the profile's colours alone, or on its whole rendering.
    pub fn flip_colour_only(&mut self, _: usize, cx: &mut Context<Self>) {
        let mut prefs = Preferences::load(&self.support);
        let on = !prefs.bool(PROOF_COLOUR_ONLY).unwrap_or(false);
        let _ = prefs.set(PROOF_COLOUR_ONLY, Value::from(on));
        if let Ok(mut p) = self.renderer.proof.lock() {
            p.colour_only = on;
        }
        if self.editing {
            self.offer();
        }
        cx.notify();
    }

    /// Profiles or a maker's zip asked for in an open panel, then loaded.
    fn ask_profiles(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = Some(tr("Choose ICC profiles, or the zip a paper maker or a lab ships them in.").into());
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                let _ = this.update(cx, |this, cx| this.load_profiles(&paths, cx));
            }
        })
        .detach();
    }

    /// `paths` installed into the person's profiles, the first chosen and what was left out said, as the app says it.
    pub fn load_profiles(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let folder = user_profiles(&self.support);
        let (installed, refused) = OutputProfile::importing(paths, &folder, &self.support.join("Scratch"));
        self.export_sheet.profiles.listed = Some(OutputProfile::installed(&OutputProfile::roots(&folder), true));
        if let Some(first) = installed.first() {
            self.choose_profile(first.clone(), cx);
        }
        self.notice = import_report(installed.len(), refused).map(|(title, message)| format!("{title}: {message}"));
        cx.notify();
    }

    /// Under the spaces while Custom is on or asked: the profiles to choose from, then loading more and the proof's
    /// colours alone.
    pub fn profile_section(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let chosen = match self.export_kept().space() {
            Space::Profile(p) => Some(p.clone()),
            _ if self.export_sheet.profiles.pending => None,
            _ => return None,
        };
        let shown = self.shown_profiles();
        let titles = profile_titles(&shown);
        let row = |(i, title): (usize, String)| {
            let lit = chosen.as_ref() == shown.get(i);
            let d = div().id(SharedString::from(format!("profile-{i}"))).px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).rounded(theme::radius_badge());
            let d = d.when(lit, |d| d.bg(c(theme::KEYCAP)).font_weight(FontWeight::SEMIBOLD)).cursor_pointer().child(title);
            d.on_click(cx.listener(move |this, _e, _w, cx| this.pick_profile(i, cx)))
        };
        let walking = self.export_sheet.profiles.listed.is_none();
        let list = div().id("profiles").max_h(px(160.0)).overflow_y_scroll().flex().flex_col().text_size(px(theme::LABEL_SIZE));
        let list = list.children(titles.into_iter().enumerate().map(row)).when(walking, |l| l.child("…"));
        let load = div().id("load-profile").h(px(28.0)).px(px(theme::SPACE_MD)).flex().items_center().rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
        let load = load.font_weight(FontWeight::SEMIBOLD).cursor_pointer().child(tr("Load a Profile…").to_string());
        let load = load.on_click(cx.listener(|this, _e, window, cx| this.ask_profiles(window, cx)));
        let papers = div().id("get-papers").h(px(28.0)).px(px(theme::SPACE_MD)).flex().items_center().rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
        let papers = papers.font_weight(FontWeight::SEMIBOLD).cursor_pointer().child(tr("Get Paper Profiles…").to_string());
        let papers = papers.on_click(cx.listener(|this, _e, _w, cx| this.open_papers(cx)));
        let only = Preferences::load(&self.support).bool(PROOF_COLOUR_ONLY).unwrap_or(false);
        let only = chosen.is_some().then(|| switch("colour-only", tr("Show only colour variation (not recommended)"), only, Studio::flip_colour_only, cx));
        let body = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(list).child(div().flex().gap(px(theme::SPACE_SM)).child(load).child(papers)).children(only);
        Some(ds::field(tr("Profile"), body.into_any_element(), "").into_any_element())
    }
}
