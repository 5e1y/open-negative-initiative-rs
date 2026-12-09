//! The paper profiles sheet, as the app's: the makers and labs that publish ICC profiles, those listed here first; a
//! maker's page read off the interface thread, each profile it offers installed or put in the Trash, any other opened.

use crate::studio::Studio;
use crate::theme::{self, c};
use crate::field::Field;
use gpui::{AnyElement, Context, Entity, FontWeight, SharedString, Window, div, prelude::*, px};
use oni_app::app::export_card::paper_sheet::Web;
use oni_app::app::export_card::{LAST_PROFILE, user_profiles};
use oni_engine::preferences::Preferences;
use oni_colour::{InstallRecord, PaperSource, Reach, Space, Url};
use oni_i18n::{tr, trn};
use std::collections::HashSet;

/// The sheet: the source shown, what its page offers and holds installed, the read and install under way.
#[derive(Default)]
pub struct Papers {
    pub shown: bool,
    source: usize,
    offered: Vec<Url>,
    installed: HashSet<Url>,
    reading: bool,
    installing: Option<Url>,
    message: Option<String>,
    /// Each read's number: a later choice of source drops an earlier page.
    reads: u64,
    /// The words a profile's title must all hold to be listed.
    pub filter: Option<Entity<Field>>,
}

fn direct(s: &PaperSource) -> bool {
    !matches!(s.reach, Reach::Browser)
}

impl Studio {
    fn record(&self) -> InstallRecord {
        let prefs = Preferences::load(&self.support);
        prefs.value(InstallRecord::KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }

    fn keep_record(&self, record: &InstallRecord) {
        if let Ok(value) = serde_json::to_value(record) {
            let _ = Preferences::load(&self.support).set(InstallRecord::KEY, value);
        }
    }

    pub fn lay_paper_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.export_sheet.papers.filter.is_none() {
            let hint = SharedString::from(tr("Filter, e.g. P900 matte").to_string());
            self.export_sheet.papers.filter = Some(cx.new(|cx| Field::new("", hint, window, cx)));
        }
    }

    /// The offered profiles whose titles hold every word of the filter, each with its place among those offered.
    fn shown_links(&self, cx: &Context<Self>) -> Vec<(usize, Url)> {
        let p = &self.export_sheet.papers;
        let filter = p.filter.as_ref().map(|f| f.read(cx).text().to_lowercase()).unwrap_or_default();
        let words: Vec<&str> = filter.split_whitespace().collect();
        let held = |u: &Url| words.iter().all(|w| PaperSource::title(u).to_lowercase().contains(w));
        p.offered.iter().enumerate().filter(|(_, u)| held(u)).map(|(i, u)| (i, u.clone())).collect()
    }

    pub fn open_papers(&mut self, cx: &mut Context<Self>) {
        self.export_sheet.papers.shown = true;
        self.pick_paper_source(0, cx);
    }

    /// A source chosen, its page read off the interface thread, the links it holds installed marked on return.
    pub fn pick_paper_source(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(source) = PaperSource::all().into_iter().nth(at) else { return };
        let p = &mut self.export_sheet.papers;
        (p.source, p.offered, p.message, p.reading) = (at, Vec::new(), None, direct(&source));
        p.reads += 1;
        let read = p.reads;
        if let Some(f) = p.filter.clone() {
            f.update(cx, |f, cx| f.typed("", cx));
        }
        cx.notify();
        if !direct(&source) {
            return;
        }
        let fetch = Web::system().fetch;
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::spawn(move || drop(tx.send(source.offered(|page| fetch(page)))));
        cx.spawn(async move |this, cx| {
            let Ok(offered) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.export_sheet.papers.reads != read {
                    return;
                }
                let (record, folder) = (this.record(), user_profiles(&this.support));
                let p = &mut this.export_sheet.papers;
                p.reading = false;
                match offered {
                    Ok(offered) => {
                        p.installed = offered.iter().filter(|u| !record.installed_files(u, &folder).is_empty()).cloned().collect();
                        p.offered = offered;
                    }
                    Err(e) => p.message = Some(oni_i18n::tr!("The page could not be read: {error}", error = e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The `row`th profile offered downloaded off the interface thread, adopted into the person's profiles, the first
    /// chosen.
    pub fn install_paper(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(link) = self.export_sheet.papers.offered.get(row).cloned().filter(|_| self.export_sheet.papers.installing.is_none()) else { return };
        self.export_sheet.papers.installing = Some(link.clone());
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let scratch = self.support.join("Scratch").join(format!("paper-download-{:08x}", stamp as u32));
        let (download, folder) = (Web::system().download, scratch.clone());
        cx.notify();
        let (tx, rx) = futures::channel::oneshot::channel();
        let asked = link.to_string();
        std::thread::spawn(move || drop(tx.send(download(&asked, &folder))));
        cx.spawn(async move |this, cx| {
            let file = rx.await.unwrap_or_else(|_| Err(String::new()));
            let _ = this.update(cx, |this, cx| {
                let message = match file {
                    Ok(file) => {
                        let mut record = this.record();
                        let profiles = user_profiles(&this.support);
                        let (installed, refused) = record.adopt(&file, &link, &profiles, &this.support.join("Scratch"));
                        this.keep_record(&record);
                        match installed.first() {
                            Some(first) => {
                                this.export_sheet.papers.installed.insert(link.clone());
                                let one = "Installed {n} profile — the export now uses “{name}”.";
                                let said = trn(one, "Installed {n} profiles — the export now uses “{name}”.", installed.len() as u64);
                                this.choose_profile(first.clone(), cx);
                                this.relist_profiles(cx);
                                said.replace("{name}", &first.name)
                            }
                            None if refused > 0 => tr("Nothing to install: the file held no RGB printer profile (CMYK profiles are not supported).").into(),
                            None => tr("Nothing to install: the file held no RGB printer profile.").into(),
                        }
                    }
                    Err(e) => oni_i18n::tr!("The download failed: {error}", error = e),
                };
                let _ = std::fs::remove_dir_all(&scratch);
                this.export_sheet.papers.installing = None;
                this.export_sheet.papers.message = Some(message);
                cx.notify();
            });
        })
        .detach();
    }

    /// The `row`th profile's files put in the Trash; the export leaves a profile it was using.
    pub fn uninstall_paper(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(link) = self.export_sheet.papers.offered.get(row).cloned().filter(|_| self.export_sheet.papers.installing.is_none()) else { return };
        let (folder, discard) = (user_profiles(&self.support), Web::system().discard);
        let mut record = self.record();
        let removed = record.uninstall(&link, &folder, |f| discard(f));
        self.keep_record(&record);
        self.export_sheet.papers.installed.remove(&link);
        self.export_sheet.papers.message = Some(if removed.is_empty() {
            tr("Nothing was left to remove.").into()
        } else {
            oni_i18n::tr!("Moved {source} to the Trash.", source = PaperSource::title(&link))
        });
        let prefs = Preferences::load(&self.support);
        if prefs.string(LAST_PROFILE).is_some_and(|p| removed.iter().any(|r| r == p)) {
            let _ = Preferences::load(&self.support).set(LAST_PROFILE, serde_json::Value::from(""));
        }
        if matches!(self.export_kept().space(), Space::Profile(p) if removed.contains(&p.path)) {
            let mut s = self.export_kept();
            s.set_space(oni_export::Settings::default().space().clone());
            self.export_saved(s, cx);
        }
        self.relist_profiles(cx);
        cx.notify();
    }

    /// The sheet over the export's while it is open.
    pub fn papers_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let p = self.export_sheet.papers.shown.then_some(&self.export_sheet.papers)?;
        let all = PaperSource::all();
        let source = &all[p.source];
        let heading = |t: &'static str| div().pt(px(theme::SPACE_SM)).text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(tr(t).to_string());
        let maker = |(i, s): (usize, &PaperSource)| {
            let d = div().id(SharedString::from(format!("maker-{i}"))).px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).rounded(theme::radius_badge());
            d.when(i == p.source, |d| d.bg(c(theme::KEYCAP)).font_weight(FontWeight::SEMIBOLD)).cursor_pointer().child(s.name)
                .on_click(cx.listener(move |this, _e, _w, cx| this.pick_paper_source(i, cx)))
        };
        let side = div().id("makers").w(px(200.0)).flex().flex_col().overflow_y_scroll().text_size(px(theme::LABEL_SIZE));
        let side = side.child(heading("Download Here")).children(all.iter().enumerate().filter(|(_, s)| direct(s)).map(maker));
        let side = side.child(heading("On the Maker’s Site")).children(all.iter().enumerate().filter(|(_, s)| !direct(s)).map(maker));
        let key = |id: SharedString, label: String| {
            let d = div().id(id).h(px(26.0)).px(px(theme::SPACE_MD)).flex().items_center().rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
            d.font_weight(FontWeight::SEMIBOLD).cursor_pointer().child(label)
        };
        let note = |t: String| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(t);
        let mut body = div().flex_1().flex().flex_col().gap(px(theme::SPACE_SM)).child(div().font_weight(FontWeight::SEMIBOLD).child(source.name)).child(note(tr(source.note).to_string()));
        if !direct(source) {
            let page = source.page;
            body = body.child(div().flex().child(key("open-page".into(), tr("Open the Maker’s Page").into()).on_click(move |_e, _w, _cx| (Web::system().open)(page))));
            body = body.child(note(tr("Download the profile for your printer and paper on the page, then choose Load a Profile… and pick the file you downloaded, zipped or not.").into()));
        } else if p.reading {
            body = body.child(note(tr("Reading the maker’s page…").into()));
        } else if p.offered.is_empty() && p.message.is_none() {
            body = body.child(note(tr("The page lists no profile right now. Open it to look by hand.").into()));
        }
        let row = |(i, u): (usize, Url)| {
            let state = if p.installing.as_ref() == Some(&u) {
                note(tr("Installing…").into()).into_any_element()
            } else if p.installed.contains(&u) {
                key(SharedString::from(format!("uninstall-{i}")), tr("Uninstall").into()).on_click(cx.listener(move |this, _e, _w, cx| this.uninstall_paper(i, cx))).into_any_element()
            } else {
                key(SharedString::from(format!("install-{i}")), tr("Install").into()).on_click(cx.listener(move |this, _e, _w, cx| this.install_paper(i, cx))).into_any_element()
            };
            div().flex().items_center().gap(px(theme::SPACE_SM)).child(div().flex_1().text_size(px(theme::LABEL_SIZE)).child(PaperSource::title(&u))).child(state)
        };
        let rows = div().id("paper-rows").flex_1().overflow_y_scroll().flex().flex_col().gap(px(theme::SPACE_XS)).children(self.shown_links(cx).into_iter().map(row));
        let filter = (direct(source) && !p.offered.is_empty()).then(|| p.filter.clone()).flatten();
        let body = body.children(filter).child(rows).children(p.message.clone().map(note));
        let done = key("papers-done".into(), tr("Done").into()).bg(c(theme::ACCENT)).on_click(cx.listener(|this, _e, _w, cx| {
            this.export_sheet.papers.shown = false;
            cx.notify();
        }));
        let title = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(tr("Paper Profiles").to_string());
        let card = div().id("papers-card").w(px(760.0)).h(px(520.0)).flex().flex_col().gap(px(theme::SPACE_MD)).p(px(theme::SPACE_MD)).rounded(theme::radius_card());
        let card = card.bg(c(theme::PANEL)).border_1().border_color(c(theme::SEPARATOR)).on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        let card = card.child(title).child(div().flex_1().flex().gap(px(theme::SPACE_MD)).min_h_0().child(side).child(body)).child(div().flex().justify_end().child(done));
        let veil = div().id("papers-veil").absolute().inset_0().occlude().flex().items_center().justify_center().bg(c(theme::VEIL));
        Some(veil.child(card).into_any_element())
    }
}
