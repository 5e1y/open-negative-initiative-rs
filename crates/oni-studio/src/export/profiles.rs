//! The export's Custom space: an installed RGB printer profile chosen, the last one kept for the next
//! time, files loaded into the person's profiles; the canvas proofs in it as the file is written, its colours alone
//! where asked. The canvas's chip opens the same choice under it, the editor staying.

use crate::ds::{self, Height, Tone};
use crate::ds::dropdown::{Chosen, Closed, Dropped, dropdown};
use crate::ds::menu::Line;
use crate::app::settings::switch;
use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use gpui::{AnyElement, Context, FontWeight, KeyDownEvent, MouseDownEvent, PathPromptOptions, Window, anchored, deferred, div, point, prelude::*};
use std::rc::Rc;
use oni_engine::export_card::{LAST_PROFILE, PROOF_COLOUR_ONLY, user_profiles};
use oni_engine::export::{import_report, listed_profiles, profile_titles};
use oni_engine::preferences::Preferences;
use oni_colour::{OutputProfile, Space};
use oni_i18n::tr;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The profiles installed, once walked, Custom asked with none to land on, and the picker's list while dropped.
#[derive(Default)]
pub struct Profiles {
    listed: Option<Vec<OutputProfile>>,
    walking: bool,
    pub pending: bool,
    dropped: Option<Dropped>,
}

/// What stops a profile: it can no longer be read, or none is installed to choose; none once it can be used among others.
pub fn trouble(chosen: &OutputProfile, installed: Option<&[OutputProfile]>) -> Option<&'static str> {
    match installed {
        _ if !chosen.is_usable() => Some(tr("This profile can no longer be read. Choose another one.")),
        Some([]) => Some(tr("No printer or paper profile is installed yet: load one, or get your paper's below.")),
        _ => None,
    }
}

/// The space segment lit: Custom while a profile is on or `pending`, still to choose, else the built-in space chosen.
pub fn space_lit(space: &Space, pending: bool) -> usize {
    let custom = pending || matches!(space, Space::Profile(_));
    if custom { Space::BUILT_IN.len() } else { Space::BUILT_IN.iter().position(|x| x == space).unwrap_or(usize::MAX) }
}

/// The picker's lines while a profile is still to choose: the choice itself, then loading one.
fn pending_lines() -> [&'static str; 2] {
    [tr("Choose a profile…"), tr("Load a Profile…")]
}

impl Profiles {
    /// The profiles installed, once walked.
    pub fn installed(&self) -> Option<&[OutputProfile]> {
        self.listed.as_deref()
    }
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

    /// Under the spaces while Custom is on or asked: the profile in its picker, or the choice still to make, then the
    /// keys that load or fetch one; in the chip's chooser, the proof's colours alone.
    pub fn profile_section(&self, chip: bool, cx: &Context<Self>) -> Option<AnyElement> {
        let on_profile = match self.export_kept().space() {
            Space::Profile(p) => Some(p.clone()),
            _ if self.export.sheet.profiles.pending => None,
            _ => return None,
        };
        let shown = self.shown_profiles();
        let at = on_profile.as_ref().and_then(|p| shown.iter().position(|s| s == p));
        let words: Vec<String> = match on_profile {
            Some(_) => profile_titles(&shown),
            None => pending_lines().map(str::to_string).to_vec(),
        };
        let value = words.get(at.unwrap_or(0)).cloned().unwrap_or_default();
        let dropped = self.export.sheet.profiles.dropped.clone();
        let picker = ds::menu::picker(PICKER, ds::menu::Face::Field, value, true, dropped.is_some(), true);
        let picker = picker.on_click(cx.listener(|this, _e, window, cx| this.drop_profiles(window, cx)));
        let list = dropped.zip(ds::geom::get(PICKER)).map(|(dropped, under)| {
            let lines: Vec<Line> = words.iter().enumerate().map(|(i, w)| Line { checked: i == at.unwrap_or(0), ..Line::new(w.clone()) }).collect();
            let this = cx.entity().downgrade();
            let chosen: Chosen = Rc::new(move |i, window, cx| {
                let _ = this.update(cx, |this, cx| this.profile_chosen(i, window, cx));
            });
            let this = cx.entity().downgrade();
            let closed: Closed = Rc::new(move |_window, cx| {
                let _ = this.update(cx, |this, cx| this.close_profiles(cx));
            });
            dropdown(PICKER, &lines, (under, 0.0, gpui::Anchor::TopLeft), &dropped, chosen, closed)
        });
        let picker = div().w_full().child(picker).children(list);
        let only = Preferences::load(&self.support).bool(PROOF_COLOUR_ONLY).unwrap_or(false);
        let only = (chip && at.is_some()).then(|| switch("colour-only", tr("Show only colour variation (not recommended)"), only, Studio::flip_colour_only, cx));
        // A key opening a window of its own closes the chooser it lies in first.
        let load = ds::key_as("load-profile", tr("Load a Profile…"), Tone::Keycap, Height::Large).on_click(cx.listener(|this, _e, window, cx| {
            this.close_space_chip(window, cx);
            this.ask_profiles(window, cx);
        }));
        let papers = ds::key_as("get-papers", tr("Get Paper Profiles…"), Tone::Keycap, Height::Large).on_click(cx.listener(|this, _e, window, cx| {
            this.close_space_chip(window, cx);
            this.open_papers(cx);
        }));
        // Side by side across the column, each on a line of its own once their words no longer fit beside each other.
        let keys = div().flex().flex_wrap().gap(px(theme::SPACE_SM)).children([load, papers].map(|k| k.flex_grow_1().whitespace_nowrap()));
        // A field's label as every form sets it, in the secondary ink at a label's weight.
        let label = div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(tr("Profile"));
        let field = div().flex().flex_col().gap(px(theme::SPACE_XS)).child(label).child(picker);
        Some(div().flex().flex_col().gap(px(theme::SPACE_MD)).child(field).children(only).child(keys).into_any_element())
    }

    /// The picker's list dropped, or taken back when it lies under it.
    fn drop_profiles(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.export.sheet.profiles.dropped.take() {
            Some(dropped) => dropped.hand_back(window, cx),
            None => self.export.sheet.profiles.dropped = Some(Dropped::new(window, cx)),
        }
        cx.notify();
    }

    /// The picker's list gone with the surface that laid it.
    pub(super) fn close_profiles(&mut self, cx: &mut Context<Self>) {
        if self.export.sheet.profiles.dropped.take().is_some() {
            cx.notify();
        }
    }

    /// A line of the picker pressed: an installed profile chosen, or, while one is still to choose, the files asked.
    fn profile_chosen(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_profiles(cx);
        match self.export_kept().space() {
            Space::Profile(_) => self.pick_profile(i, cx),
            _ if i == 1 => {
                self.close_space_chip(window, cx);
                self.ask_profiles(window, cx);
            }
            _ => {}
        }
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
            self.close_profiles(cx);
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
        let space = space_lit(s.space(), self.export.sheet.profiles.pending);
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
        // The chip's own press toggles it, and the profile picker's list lies outside it: only a press beside all closes it.
        let panel = panel.on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, window, cx| {
            let menu = this.export.sheet.profiles.dropped.is_some().then_some(LIST);
            if ![Some(CHIP), menu].into_iter().flatten().any(|n| crate::ds::geom::get(n).is_some_and(|b| b.contains(&e.position))) {
                this.close_space_chip(window, cx);
            }
        }));
        let panel = panel.child(head).child(body).children(self.profile_section(true, cx)).child(crate::ds::geom::probe("space-chooser"));
        let at = point(chip.center().x - px(theme::POPOVER_WIDTH) / 2.0, chip.bottom());
        Some(deferred(anchored().position(at).snap_to_window().child(panel)).with_priority(1).into_any_element())
    }
}

/// The canvas's colour-space chip, which the chooser drops under.
pub const CHIP: &str = "profile-chip";
/// The profile's picker and the list it drops.
const PICKER: &str = "export-profile";
const LIST: &str = "export-profile-menu";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_stays_lit_while_its_profile_is_still_to_choose() {
        let p3 = Space::BUILT_IN.iter().position(|s| *s == Space::DisplayP3).unwrap();
        assert_eq!(space_lit(&Space::DisplayP3, true), Space::BUILT_IN.len(), "Custom asked, the space kept until a profile comes");
        // Twin: nothing asked, the built-in space chosen stays lit.
        assert_eq!(space_lit(&Space::DisplayP3, false), p3);
    }

    #[test]
    fn a_profile_says_what_stops_it_and_nothing_once_it_can_be_used() {
        let folder = std::env::temp_dir().join(format!("oni-profile-trouble-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut header = vec![0u8; 128];
        header[12..20].copy_from_slice(b"prtrRGB ");
        header[36..40].copy_from_slice(b"acsp");
        let path = folder.join("Paper.icc");
        std::fs::write(&path, &header).unwrap();
        let paper = OutputProfile::new(path.to_string_lossy().into_owned());
        let gone = OutputProfile::new(folder.join("Gone.icc").to_string_lossy().into_owned());
        assert_eq!(trouble(&gone, Some(std::slice::from_ref(&paper))), Some("This profile can no longer be read. Choose another one."));
        assert_eq!(trouble(&paper, Some(&[])), Some("No printer or paper profile is installed yet: load one, or get your paper's below."));
        assert_eq!(trouble(&paper, None), None, "the list still walked says nothing yet");
        // Twin: a profile read among those installed says nothing.
        assert_eq!(trouble(&paper, Some(std::slice::from_ref(&paper))), None);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
