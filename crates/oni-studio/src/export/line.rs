//! Each photo's line on the export's card: its file's name, then the camera, lens, film stock, speed, date, artist and
//! copyright its EXIF carries, read off this thread as the card opens, each typed or picked from its list.

use crate::ds::text_field::{Committed, Field};
use crate::ds::text_field::lines::Look;
use crate::kit::known::KnownAt;
use crate::studio::Studio;
use gpui::{AppContext, Context, Entity, SharedString, Window};
use oni_engine::export::{Line, film_speeds, opening_line};
use oni_engine::export_card::{ARTIST, COPYRIGHT};
use oni_engine::preferences::Preferences;
use oni_i18n::{marked, tr};
use oni_library::collection::Gear;
use oni_settings::PipelineSettings;
use oni_settings::film::stocks;
use oni_tldb::Kind;
use std::path::{Path, PathBuf};

/// What each field of a line writes, in the card's order.
pub const LINE: [&str; 8] = ["name", "camera", "lens", "film", "iso", "date", "artist", "copyright"];

/// The photos the card opened on and, once read, each one's line and framed pixels; the 8-bit sources among them, the
/// lines' fields, whether the EXIF's cards are folded, and the line a chevron's menu answers.
#[derive(Default)]
pub struct Lines {
    pub paths: Vec<PathBuf>,
    pub rows: Vec<Option<Line>>,
    pub sizes: Vec<Option<(f64, f64)>>,
    pub low: usize,
    /// Each photo's place on its roll, which a contact sheet prints under it.
    pub numbers: Vec<Option<usize>>,
    pub fields: Vec<[Entity<Field>; 8]>,
    pub folded: bool,
    pub picking: usize,
    /// The reading the card waits for, an older one dropped as it lands.
    reading: usize,
    /// The lines whose camera or lens a hand named, which join the collection once the export writes them.
    typed: Vec<(usize, Gear)>,
}

/// What a line's reading hands back: its line, its pixels once framed, whether its source holds 8 bits a channel.
type Read = (Line, Option<(f64, f64)>, bool);

/// `path`'s line, its framed pixels under `settings` and its source's depth, read from its files alone.
fn read(path: &Path, settings: &PipelineSettings, (artist, copyright): (&str, &str), defaults: &oni_engine::export::Defaults) -> Read {
    let line = opening_line(path, None, artist, copyright, defaults);
    let full = oni_decode::full_size(path).map(|(w, h)| settings.geometry.kept_pixels((w as f64, h as f64)));
    (line, full, oni_decode::is_low_precision(path))
}

/// Each of `paths`' place on its roll, its rank among the photos of its folder as the gallery lists them.
fn numbered(paths: &[PathBuf], listed: &[String]) -> Vec<Option<usize>> {
    use oni_library::paths::{normal, parent};
    let paths: Vec<String> = paths.iter().map(|p| normal(&p.to_string_lossy()).into_owned()).collect();
    let mut folders = std::collections::HashMap::new();
    for folder in paths.iter().map(|p| parent(p)) {
        folders.entry(folder.clone()).or_insert_with(|| listed.iter().filter(|q| parent(q) == folder).cloned().collect());
    }
    oni_engine::contact::ranks(&paths, &folders)
}

/// A line's film as its field shows it: a stock as the screen names it, a generic one translated, any other as written.
fn shown_film(film: &str) -> String {
    stocks().iter().find(|k| k.display_name == film).map_or_else(|| film.to_string(), crate::prepare::named)
}

/// The stock a typed or picked name stands for, by the name its file writes or the one the screen shows.
fn film_named(typed: &str) -> Option<oni_settings::film::FilmStockKind> {
    let typed = typed.to_lowercase();
    stocks().iter().find(|k| k.display_name.to_lowercase() == typed || crate::prepare::named(k).to_lowercase() == typed).copied()
}

impl Studio {
    /// The lines of the photos the export writes, read off this thread: those the editor holds as it holds them, each
    /// other as its sidecar keeps it.
    pub fn read_lines(&mut self, cx: &mut Context<Self>) {
        let paths: Vec<PathBuf> = self.export_scope().into_iter().map(PathBuf::from).collect();
        let live = self.held_live();
        let l = &mut self.export.sheet.line;
        l.reading += 1;
        let reading = l.reading;
        (l.rows, l.sizes, l.low, l.picking) = (vec![None; paths.len()], vec![None; paths.len()], 0, 0);
        l.fields.clear();
        l.typed.clear();
        l.paths = paths.clone();
        l.numbers = numbered(&paths, &self.paths);
        let prefs = Preferences::load(&self.support);
        let (artist, copyright) = (prefs.string(ARTIST).unwrap_or_default().to_string(), prefs.string(COPYRIGHT).unwrap_or_default().to_string());
        let defaults = self.kit_defaults();
        let lines = cx.background_spawn(async move {
            let kept = |p: &Path| oni_settings::sidecar::read(p, oni_decode::decodes_via_mosaic(p)).map(|l| l.settings).unwrap_or_default();
            let settings = |p: &Path| live.iter().find(|(o, _)| o == p).map_or_else(|| kept(p), |(_, s)| s.clone());
            paths.iter().map(|p| read(p, &settings(p), (&artist, &copyright), &defaults)).collect::<Vec<Read>>()
        });
        cx.spawn(async move |this, cx| {
            let lines = lines.await;
            let _ = this.update(cx, |this, cx| {
                let l = &mut this.export.sheet.line;
                if l.reading == reading {
                    l.low = lines.iter().filter(|r| r.2).count();
                    (l.rows, l.sizes) = lines.into_iter().map(|(line, size, _)| (Some(line), size)).unzip();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Each line's fields made once a window holds them, each laid on its line unless a hand types in it.
    pub fn lay_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let holders = ["", marked("e.g. Leica M6"), marked("e.g. Summicron 50 mm"), marked("Choose…"), marked("e.g. 400")];
        let holders = [&holders[..], &[marked("e.g. 2026-09-05 10:00:00"), marked("e.g. Jane Doe"), marked("e.g. © 2026 Jane Doe")]].concat();
        while self.export.sheet.line.fields.len() < self.export.sheet.line.rows.len() {
            let at = self.export.sheet.line.fields.len();
            let made: [Entity<Field>; 8] = std::array::from_fn(|i| {
                let made = cx.new(|cx| Field::new("", SharedString::from(tr(holders[i]).to_string()), window, cx));
                made.update(cx, |f, _| f.look = if (1..5).contains(&i) { Look::Menu } else { Look::Well });
                cx.subscribe(&made, move |this, _f, Committed(text), cx| this.line_edited(at, i, text, cx)).detach();
                made
            });
            for i in [1, 2, 4] {
                self.known_watch(KnownAt::Line(at, i), &made[i], window, cx);
            }
            self.export.sheet.line.fields.push(made);
        }
        let l = &self.export.sheet.line;
        for (fields, row) in l.fields.iter().zip(&l.rows) {
            let Some(line) = row else { continue };
            let m = &line.row.metadata;
            let texts = [&line.row.name, &m.camera, &m.lens, &shown_film(&m.film), &m.iso, &oni_engine::export::shown_date(&m.date), &m.artist, &m.copyright];
            for (f, text) in fields.iter().zip(texts) {
                f.update(cx, |f, cx| f.hold(text, window, cx));
            }
        }
    }

    /// A field of the line a chevron's menu answers committed.
    pub fn line_typed(&mut self, i: usize, text: &str, cx: &mut Context<Self>) {
        self.line_edited(self.export.sheet.line.picking, i, text, cx);
    }

    /// A field of line `at` committed, that line alone written: a stock only by a name the catalogue holds, a date only
    /// once it reads as one; a line not yet read takes nothing. A camera or a lens named is marked for the collection.
    pub fn line_edited(&mut self, at: usize, i: usize, text: &str, cx: &mut Context<Self>) {
        let l = &mut self.export.sheet.line;
        let Some(Some(line)) = l.rows.get_mut(at) else { return };
        let gear = match LINE[i] {
            "camera" => Some(Gear::Body),
            "lens" => Some(Gear::Lens),
            _ => None,
        };
        if let Some(gear) = gear.filter(|g| !l.typed.contains(&(at, *g))) {
            l.typed.push((at, gear));
        }
        let (m, t) = (&mut line.row.metadata, text.trim().to_string());
        match LINE[i] {
            "name" if !t.is_empty() => line.row.name = t,
            "camera" => m.camera = t,
            "lens" => m.lens = t,
            "iso" => m.iso = t,
            "date" => m.date = oni_settings::exif::date_of(&t).unwrap_or_else(|| m.date.clone()),
            "artist" => m.artist = t,
            "copyright" => m.copyright = t,
            "film" => match film_named(&t) {
                Some(kind) => line.pick_film(&kind),
                None => m.film.clear(),
            },
            _ => {}
        }
        cx.notify();
    }

    /// The camera and the lens a hand named on a line, as `b` writes them, join the collection; none from a batch whose
    /// lines are not the sheet's.
    pub(super) fn learn_gear(&mut self, b: &super::Batch) {
        let typed = std::mem::take(&mut self.export.sheet.line.typed);
        for (at, gear) in typed.into_iter().filter(|_| b.lined) {
            let Some(m) = b.photos.get(at).map(|p| &p.line.row.metadata) else { continue };
            self.kit_note(gear, if gear == Gear::Body { &m.camera } else { &m.lens });
        }
    }

    /// The choices a field's chevron offers: the Kit's bodies or lenses, every film stock, every film speed.
    pub fn line_choices(&self, i: usize) -> Vec<String> {
        match LINE[i] {
            "camera" => self.kit.kept.of(Kind::Camera).map(|p| p.name.clone()).collect(),
            "lens" => self.kit.kept.of(Kind::Lens).map(|p| p.name.clone()).collect(),
            "film" => stocks().iter().map(crate::prepare::named).collect(),
            "iso" => film_speeds(),
            _ => Vec::new(),
        }
    }

    /// The EXIF's cards folded to their key on every line, or shown again.
    pub fn fold_line(&mut self, folded: bool, cx: &mut Context<Self>) {
        self.export.sheet.line.folded = folded;
        cx.notify();
    }

    /// The first line's framed pixels, which the size fields and the facts read.
    pub fn first_size(&self) -> Option<(f64, f64)> {
        self.export.sheet.line.sizes.first().copied().flatten()
    }
    /// What a check reads of the lines: each one's name, artist and pixels, the 8-bit sources, the fold, the key's words.
    pub fn lines_state(&self) -> serde_json::Value {
        let l = &self.export.sheet.line;
        let row = |(r, s): (&Option<Line>, &Option<(f64, f64)>)| {
            r.as_ref().map(|r| (&r.row.name, &r.row.metadata)).map(|(name, m)| {
                let film = serde_json::json!({ "written": m.film, "shown": shown_film(&m.film) });
                serde_json::json!({ "name": name, "artist": m.artist, "camera": m.camera, "film": film, "size": s })
            })
        };
        let rows: Vec<_> = l.rows.iter().zip(&l.sizes).map(row).collect();
        let key = crate::export::screen::key_title(l.paths.len(), self.on_contact_sheet());
        let running = self.export.running.is_some();
        let low = crate::export::screen::low_precision(l.low, l.paths.len());
        let shown = self.export.sheet.open.then(|| self.export_card_place().map(|(at, _)| at)).flatten();
        let key = if running { tr("Exporting…").to_string() } else { key };
        let sheet = self.on_contact_sheet().then(|| self.sheet_drawn().map(|(size, _)| size)).flatten();
        let subtitle = self.export_subtitle();
        let flight = self.export_leg().map(|leg| leg.name());
        serde_json::json!({ "rows": rows, "low": low, "folded": l.folded, "key": key, "card": shown, "sheet": sheet, "subtitle": subtitle, "flight": flight })
    }
}
