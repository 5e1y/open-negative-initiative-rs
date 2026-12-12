//! The paper profiles sheet: the makers and labs that publish ICC profiles, those listed here first; a
//! maker's page read off the interface thread, each profile it offers installed or put in the Trash, any other opened.

use crate::ds::keycap;
use crate::ds::text_field::Field;
use crate::ds::theme::{self, c, px};
use crate::ds::{self, Height, Tone};
use crate::library::column::{self, row};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, Entity, FontWeight, MouseButton, SharedString, Window, div, prelude::*};
use oni_engine::export_card::papers::Web;
use oni_engine::export_card::{LAST_PROFILE, user_profiles};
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
        if self.export.sheet.papers.filter.is_none() {
            let hint = SharedString::from(tr("Filter, e.g. P900 matte").to_string());
            self.export.sheet.papers.filter = Some(cx.new(|cx| Field::new("", hint, window, cx)));
        }
    }

    /// The offered profiles whose titles hold every word of the filter, each with its place among those offered.
    fn shown_links(&self, cx: &Context<Self>) -> Vec<(usize, Url)> {
        let p = &self.export.sheet.papers;
        let filter = p.filter.as_ref().map(|f| f.read(cx).text().to_lowercase()).unwrap_or_default();
        let words: Vec<&str> = filter.split_whitespace().collect();
        let held = |u: &Url| words.iter().all(|w| PaperSource::title(u).to_lowercase().contains(w));
        p.offered.iter().enumerate().filter(|(_, u)| held(u)).map(|(i, u)| (i, u.clone())).collect()
    }

    pub fn open_papers(&mut self, cx: &mut Context<Self>) {
        self.export.sheet.papers.shown = true;
        self.pick_paper_source(0, cx);
    }

    /// A source chosen, its page read off the interface thread, the links it holds installed marked on return.
    pub fn pick_paper_source(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(source) = PaperSource::all().into_iter().nth(at) else { return };
        let p = &mut self.export.sheet.papers;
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
                if this.export.sheet.papers.reads != read {
                    return;
                }
                let (record, folder) = (this.record(), user_profiles(&this.support));
                let p = &mut this.export.sheet.papers;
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
        let Some(link) = self.export.sheet.papers.offered.get(row).cloned().filter(|_| self.export.sheet.papers.installing.is_none()) else { return };
        self.export.sheet.papers.installing = Some(link.clone());
        self.export.sheet.papers.message = Some(oni_i18n::tr!("Downloading {source}", source = PaperSource::title(&link)));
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
                                this.export.sheet.papers.installed.insert(link.clone());
                                let said = trn("Installed {n} profile — the export now uses “{name}”.", "Installed {n} profiles — the export now uses “{name}”.", installed.len() as u64);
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
                this.export.sheet.papers.installing = None;
                this.export.sheet.papers.message = Some(message);
                cx.notify();
            });
        })
        .detach();
    }

    /// The `row`th profile's files put in the Trash; the export leaves a profile it was using.
    pub fn uninstall_paper(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(link) = self.export.sheet.papers.offered.get(row).cloned().filter(|_| self.export.sheet.papers.installing.is_none()) else { return };
        let (folder, discard) = (user_profiles(&self.support), Web::system().discard);
        let mut record = self.record();
        let removed = record.uninstall(&link, &folder, |f| discard(f));
        self.keep_record(&record);
        self.export.sheet.papers.installed.remove(&link);
        self.export.sheet.papers.message = Some(if removed.is_empty() {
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

    /// The sheet over the export's while it is open: its title and Done over the makers' column and what the one
    /// picked offers.
    pub fn papers_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let p = self.export.sheet.papers.shown.then_some(&self.export.sheet.papers)?;
        let done = ds::cap("papers-done", None, tr("Done"), theme::ACCENT, true).on_click(cx.listener(|this, _e, _w, cx| {
            this.export.sheet.papers.shown = false;
            cx.notify();
        }));
        let head = div().flex().items_center().justify_between().px(px(theme::SPACE_LG)).py(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        let head = head.child(ds::title(tr("Paper Profiles"))).child(done);
        let source = PaperSource::all().into_iter().nth(p.source)?;
        let body = div().flex_1().min_h_0().flex().child(self.paper_makers(cx)).child(self.paper_offer(&source, cx));
        let (wide, tall) = theme::PAPER_SHEET;
        let card = ds::outward(theme::PANEL, theme::radius_card(), 1.0).id("papers-card").w(px(wide)).h(px(tall)).max_h_full();
        let card = card.flex().flex_col().child(head).child(body).on_mouse_down(MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        Some(ds::veil("papers-veil", card).into_any_element())
    }

    /// The makers whose profiles download here, then those whose site opens, each a row of the column.
    fn paper_makers(&self, cx: &Context<Self>) -> impl IntoElement {
        let (all, picked) = (PaperSource::all(), self.export.sheet.papers.source);
        let group = |title: &'static str, here: bool, glyph: &'static str| {
            let heading = div().pb(px(theme::SPACE_XS)).text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(tr(title));
            let rows = all.iter().enumerate().filter(|(_, s)| direct(s) == here).map(|(i, s)| {
                let words = div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(s.name);
                let row = row(SharedString::from(format!("maker-{i}")), 0, i == picked).child(column::glyph(glyph)).child(words);
                row.on_click(cx.listener(move |this, _e, _w, cx| this.pick_paper_source(i, cx)))
            });
            div().flex().flex_col().child(heading).children(rows)
        };
        let side = div().flex().flex_col().gap(px(theme::SPACE_MD)).pt(px(theme::SPACE_SM)).px(px(theme::SPACE_SM)).pb(px(theme::SPACE_MD));
        let side = side.child(group(oni_i18n::marked("Download Here"), true, "archive")).child(group(oni_i18n::marked("On the Maker’s Site"), false, "arrow-right"));
        ds::scroller::scrolled_on("makers", side).w(px(theme::PAPER_MAKERS)).flex_none()
    }

    /// What `source` offers in a well: its name and note, its page's key, then its profiles under their filter, each
    /// installed or put in the Trash, or what keeps them from showing.
    fn paper_offer(&self, source: &PaperSource, cx: &Context<Self>) -> Div {
        let p = &self.export.sheet.papers;
        let note = |t: &str| ds::note(t.to_string(), false);
        let name = div().font_family(crate::wrapped::view::DISPLAY).font_weight(FontWeight::BLACK).text_size(px(theme::HEADLINE_SIZE));
        let name = name.line_height(px(theme::HEADLINE_LINE)).text_color(c(theme::TEXT)).child(source.name);
        let page = source.page;
        let open = ds::key_when("open-page", tr("Open the Maker’s Page"), Tone::Keycap, Height::Regular, true).on_click(move |_e, _w, _cx| (Web::system().open)(page));
        let well = div().flex_1().min_h_0().flex().flex_col().gap(px(theme::SPACE_MD)).p(px(theme::SPACE_LG)).rounded(theme::radius_card()).bg(c(theme::CANVAS));
        let well = well.child(name).child(note(tr(source.note))).child(div().flex().child(open));
        let shown = direct(source) && !p.reading && !p.offered.is_empty();
        let said = if !direct(source) {
            Some(tr("Download the profile for your printer and paper on the page, then choose Load a Profile… and pick the file you downloaded, zipped or not."))
        } else if p.reading {
            Some(tr("Reading the maker’s page…"))
        } else {
            p.offered.is_empty().then(|| tr("The page lists no profile right now. Open it to look by hand."))
        };
        let busy = p.installing.is_some();
        // As tall installing as with its key, so the list never jumps.
        let row = |(i, u): (usize, Url)| {
            let title = div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().text_color(c(theme::TEXT_SECONDARY));
            let state = match (p.installing.as_ref() == Some(&u), p.installed.contains(&u)) {
                (true, _) => note(tr("Installing…")).into_any_element(),
                (false, true) => {
                    let id = format!("uninstall-{i}");
                    let t = keycap::touch(&id, !busy);
                    let reached = t.over || t.held || keycap::focus::holds(&id);
                    let key = ds::key_when(SharedString::from(id), tr("Uninstall"), Tone::Keycap, Height::Regular, !busy);
                    key.when(reached, |d| d.text_color(c(theme::DESTRUCTIVE))).on_click(cx.listener(move |this, _e, _w, cx| this.uninstall_paper(i, cx))).into_any_element()
                }
                (false, false) => {
                    let key = ds::key_when(SharedString::from(format!("install-{i}")), tr("Install"), Tone::Keycap, Height::Regular, !busy);
                    key.on_click(cx.listener(move |this, _e, _w, cx| this.install_paper(i, cx))).into_any_element()
                }
            };
            let line = div().flex().items_center().gap(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).min_h(px(theme::KEY + 2.0 * theme::SPACE_XS));
            line.child(title.child(PaperSource::title(&u))).child(state)
        };
        let rows = shown.then(|| {
            let rows = div().flex().flex_col().children(self.shown_links(cx).into_iter().map(row));
            ds::scroller::scrolled_on("paper-rows", rows).flex_1().min_h_0()
        });
        let filter = shown.then(|| p.filter.clone()).flatten();
        let well = well.children(said.map(note)).children(filter).children(rows).children(p.message.as_deref().map(note));
        div().flex_1().min_w_0().flex().flex_col().pt(px(theme::SPACE_SM)).pr(px(theme::SPACE_SM)).pb(px(theme::SPACE_SM)).child(well)
    }
}
