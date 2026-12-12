//! The export's Custom space: an installed RGB printer profile chosen, the last one kept for the next
//! time, files loaded into the person's profiles; the canvas proofs in it as the file is written, its colours alone
//! where asked. The canvas's chip opens the same choice under it, the editor staying.

use crate::ds::self;
use crate::app::settings::switch;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, FontWeight, KeyDownEvent, MouseDownEvent, PathPromptOptions, SharedString, Window, anchored, deferred, div, point, prelude::*};
use crate::ds::theme::px;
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
    /// The profiles installed, walked once off the interface thread, ColorSync's included.
    pub fn list_profiles(&mut self, cx: &mut Context<Self>) {
        if self.export.sheet.profiles.walking {
            return;
        }
        self.export.sheet.profiles.walking = true;
        let folder = user_profiles(&self.support);
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::spawn(move || drop(tx.send(OutputProfile::installed(&OutputProfile::roots(&folder), true))));
        cx.spawn(async move |this, cx| {
            let listed = rx.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.export.sheet.profiles.listed = Some(listed);
                cx.notify();
            });
        })
        .detach();
    }

    /// The profiles walked again, as one was installed or removed.
    pub fn relist_profiles(&mut self, cx: &mut Context<Self>) {
        self.export.sheet.profiles.walking = false;
        self.list_profiles(cx);
    }

    /// Custom: the last profile chosen, else the first usable one installed, else none until one is chosen or loaded.
    pub fn pick_custom(&mut self, cx: &mut Context<Self>) {
        let last = Preferences::load(&self.support).string(LAST_PROFILE).map(str::to_string);
        let last = last.filter(|p| OutputProfile::is_printer_at(Path::new(p))).map(OutputProfile::new);
        let first = || self.export.sheet.profiles.listed.iter().flatten().find(|p| p.is_usable()).cloned();
        match last.or_else(first) {
            Some(p) => self.choose_profile(p, cx),
            None => {
                self.export.sheet.profiles.pending = true;
                cx.notify();
            }
        }
    }

    pub fn choose_profile(&mut self, p: OutputProfile, cx: &mut Context<Self>) {
        let _ = Preferences::load(&self.support).set(LAST_PROFILE, Value::from(p.path.clone()));
        self.export.sheet.profiles.pending = false;
        let mut s = self.export_kept();
        s.set_space(Space::Profile(p));
        self.export_saved(s, cx);
    }

    /// The profiles the list shows: the installed ones, the chosen one first when it is not among them.
    fn shown_profiles(&self) -> Vec<OutputProfile> {
        let installed = self.export.sheet.profiles.listed.clone().unwrap_or_default();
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

    /// `paths` installed into the person's profiles, the first chosen and what was left out said.
    pub fn load_profiles(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let folder = user_profiles(&self.support);
        let (installed, refused) = OutputProfile::importing(paths, &folder, &self.support.join("Scratch"));
        self.export.sheet.profiles.listed = Some(OutputProfile::installed(&OutputProfile::roots(&folder), true));
        if let Some(first) = installed.first() {
            self.choose_profile(first.clone(), cx);
        }
        if let Some((title, message)) = import_report(installed.len(), refused) {
            self.notice.tell(title, message);
        }
        cx.notify();
    }

    /// Under the spaces while Custom is on or asked: the profiles to choose from, then loading more and the proof's
    /// colours alone.
    pub fn profile_section(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let chosen = match self.export_kept().space() {
            Space::Profile(p) => Some(p.clone()),
            _ if self.export.sheet.profiles.pending => None,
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
        let walking = self.export.sheet.profiles.listed.is_none();
        let list = div().flex().flex_col().text_size(px(theme::LABEL_SIZE));
        let list = list.children(titles.into_iter().enumerate().map(row)).when(walking, |l| l.child("…"));
        let list = crate::ds::scroller::scrolled_on("profiles", list).max_h(px(160.0));
        let load = div().id("load-profile").h(px(28.0)).px(px(theme::SPACE_MD)).flex().items_center().rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
        let load = load.font_weight(FontWeight::SEMIBOLD).cursor_pointer().child(tr("Load a Profile…").to_string());
        // A key opening a window of its own closes the chooser it lies in first.
        let load = load.on_click(cx.listener(|this, _e, window, cx| {
            this.close_space_chip(window, cx);
            this.ask_profiles(window, cx);
        }));
        let papers = div().id("get-papers").h(px(28.0)).px(px(theme::SPACE_MD)).flex().items_center().rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
        let papers = papers.font_weight(FontWeight::SEMIBOLD).cursor_pointer().child(tr("Get Paper Profiles…").to_string());
        let papers = papers.on_click(cx.listener(|this, _e, window, cx| {
            this.close_space_chip(window, cx);
            this.open_papers(cx);
        }));
        let only = Preferences::load(&self.support).bool(PROOF_COLOUR_ONLY).unwrap_or(false);
        let only = chosen.is_some().then(|| switch("colour-only", tr("Show only colour variation (not recommended)"), only, Studio::flip_colour_only, cx));
        let body = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(list).child(div().flex().gap(px(theme::SPACE_SM)).child(load).child(papers)).children(only);
        Some(ds::field(tr("Profile"), body.into_any_element(), "").into_any_element())
    }

    /// The canvas's chip pressed: the colour-space chooser opens under it holding the keys, the profiles walked for
    /// Custom; pressed again, it closes.
    pub fn toggle_space_chip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.export.sheet.chooser.is_some() {
            return self.close_space_chip(window, cx);
        }
        let keys = cx.focus_handle();
        window.focus(&keys, cx);
        self.export.sheet.chooser = Some(keys);
        self.list_profiles(cx);
        cx.notify();
    }

    /// The chooser closed, the keys back with the photos.
    pub fn close_space_chip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.export.sheet.chooser.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// The chooser under the canvas's chip, over everything: the colour space the canvas and the export share, what it
    /// is for, and the profile Custom proofs on; Escape or a press outside closes it.
    pub fn space_chooser(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let keys = self.export.sheet.chooser.clone()?;
        let chip = crate::ds::geom::get(CHIP)?;
        let s = self.export_kept();
        let spaces = [tr("sRGB"), tr("P3"), tr("Adobe RGB"), tr("ProPhoto"), tr("Custom")].map(str::to_string);
        let custom = matches!(s.space(), Space::Profile(_)) || self.export.sheet.profiles.pending;
        let space = Space::BUILT_IN.iter().position(|x| x == s.space()).unwrap_or(if custom { Space::BUILT_IN.len() } else { usize::MAX });
        let title = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(tr("Colour space"));
        let head = div().flex().flex_col().gap(px(theme::SPACE_XS)).child(title).child(ds::note(tr("Shared by the canvas and the export."), false));
        let tabs = crate::app::settings::segments("space", &spaces, space, Studio::pick_space, cx);
        let body = div().flex().flex_col().gap(px(theme::SPACE_XS)).child(tabs).child(self.space_notes(s.space()));
        let panel = crate::ds::menu::surface("space-chooser").w(px(theme::POPOVER_WIDTH)).p(px(theme::SPACE_MD)).gap(px(theme::SPACE_MD));
        let panel = panel.track_focus(&keys).on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
            if e.keystroke.key == "escape" {
                cx.stop_propagation();
                this.close_space_chip(window, cx);
            }
        }));
        // The chip's own press toggles it: only a press beside both closes it here.
        let panel = panel.on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, window, cx| {
            if !crate::ds::geom::get(CHIP).is_some_and(|b| b.contains(&e.position)) {
                this.close_space_chip(window, cx);
            }
        }));
        let panel = panel.child(head).child(body).children(self.profile_section(cx)).child(crate::ds::geom::probe("space-chooser"));
        let at = point(chip.center().x - px(theme::POPOVER_WIDTH) / 2.0, chip.bottom());
        Some(deferred(anchored().position(at).snap_to_window().child(panel)).with_priority(1).into_any_element())
    }
}

/// The canvas's colour-space chip, which the chooser drops under.
pub const CHIP: &str = "profile-chip";
