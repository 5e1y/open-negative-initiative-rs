//! The gallery's Info column: its name, film stock, shot date, camera body and lens,
//! each written on the roll as one step the keys take back, as Return or the focus leaving commits it.

use crate::ds::{self, Told};
use crate::ds::text_field::{Committed, Field};
use crate::ds::text_field::lines::Look;
use crate::ds::icons::icon;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Entity, SharedString, Window, div, prelude::*};
use crate::ds::theme::px;
use oni_i18n::tr;
use oni_library::folders;
use oni_library::history::Marker;
use oni_settings::{ConversionMode, Date, Film};
use std::path::Path;

/// What a field of the column writes on the roll.
#[derive(Clone, Copy)]
enum Writes {
    Name,
    Body,
    Lens,
    Date,
    Stock,
    /// Clear Shot Date: the roll dated by its first photo again.
    Undated,
}

/// The listing the roll's Change key opens.
const ROLL_STOCKS: &str = "info.stocks";

/// The column's fields, made once a window holds them, for the folder they show.
pub struct Info {
    folder: String,
    name: Entity<Field>,
    body: Entity<Field>,
    lens: Entity<Field>,
    date: [Entity<Field>; 3],
    /// The first photo's capture, shown while the roll has no date of its own.
    captured: Option<Date>,
    /// The film the folder's photos all name, read again after every step of the gallery's history.
    named: Option<Option<Film>>,
    /// The folder's marker, read off the disk once and kept as the store writes it, never on every frame.
    marker: Option<Option<Film>>,
    /// The first photo's film type, which names the stock a roll without one of its own takes.
    mode: Option<ConversionMode>,
}

/// The film `photos` all name, as their sidecars were last read into `gear`; none where one names none or another.
fn named(photos: &[String], gear: &std::collections::HashMap<String, oni_library::Entry>) -> Option<Film> {
    let mut films = photos.iter().map(|p| gear.get(p).and_then(|e| e.film.clone()));
    let first = films.next()??;
    films.all(|f| f.is_some_and(|f| f.id == first.id)).then_some(first)
}

/// The month, day and year the date fields show.
fn shown_date(film: &Film, captured: Option<Date>) -> [String; 3] {
    let (y, m, d) = oni_library::info::ymd(film.shot_date.or(captured).unwrap_or_else(Date::now));
    [m.to_string(), d.to_string(), y.to_string()]
}

/// The date the fields spell: month and year must read as numbers, the day falls back on the first.
fn spelled([month, day, year]: [&str; 3]) -> Option<Date> {
    match (month.trim().parse::<u32>(), year.trim().parse::<i32>()) {
        (Ok(m), Ok(y)) => oni_library::info::made(y, m, day.trim().parse().unwrap_or(1)),
        _ => None,
    }
}

impl Studio {
    fn folder(&self) -> String {
        self.roll_folder()
    }

    /// The folder's photos the gallery shows, those in the ONI Trash left out.
    fn members(&self, folder: &str) -> Vec<String> {
        self.paths.iter().filter(|p| folders::parent(p) == folder && !self.gallery.trashed.contains(*p)).cloned().collect()
    }

    /// The roll the column shows: the folder's marker, else the film its photos all name, else
    /// one named after the folder; true where a marker holds it or will.
    pub fn roll_shown(&mut self) -> Option<(Film, bool)> {
        let written = self.store.marked.take();
        let info = self.gallery.sides.info.as_mut()?;
        let folder = info.folder.clone();
        if let Some((_, film)) = written.filter(|(at, _)| *at == folder) {
            info.marker = Some(film);
        }
        if let Some(film) = info.marker.get_or_insert_with(|| folders::roll(&folder)).clone() {
            return Some((film, true));
        }
        let members = self.members(&folder);
        let gallery = &mut self.gallery;
        let info = gallery.sides.info.as_mut()?;
        let named = info.named.get_or_insert_with(|| named(&members, &gallery.gear)).clone();
        Some(named.map_or_else(|| (Film::new(&folders::name(&folder)), true), |film| (film, false)))
    }

    /// The roll `roll_shown` last read: `lay_info` reads the marker and the photos' film before any frame draws it.
    pub(crate) fn info_film(&self) -> Option<Film> {
        let info = self.gallery.sides.info.as_ref()?;
        let marked = info.marker.clone().flatten();
        Some(marked.or_else(|| info.named.clone().flatten()).unwrap_or_else(|| Film::new(&folders::name(&info.folder))))
    }

    /// The film the photos name and the folder's marker read again, as a step or another app may have moved them.
    pub fn info_stale(&mut self) {
        if let Some(info) = self.gallery.sides.info.as_mut() {
            (info.named, info.marker) = (None, None);
        }
        self.gallery.sides.project.iter_mut().for_each(crate::gallery::side_column::ProjectInfo::stale);
    }

    /// The fields made for the folder shown, or laid anew on what its roll holds.
    pub fn lay_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.folder();
        if self.gallery.sides.info.as_ref().is_none_or(|i| i.folder != folder) {
            let first = Path::new(self.paths.iter().find(|p| folders::parent(p) == folder).unwrap_or(&self.paths[0]));
            let captured = oni_library::relink::stamp(first).and_then(|s| s.captured_at);
            let mode = oni_settings::sidecar::read(first, oni_decode::decodes_via_mosaic(first)).ok().map(|l| l.settings.mode);
            let mut field = |placeholder: &'static str, writes: Writes, cx: &mut Context<Self>| {
                let made = cx.new(|cx| Field::new("", SharedString::from(tr(placeholder).to_string()), window, cx));
                cx.subscribe(&made, move |this, _f, Committed(text), cx| this.info_committed(writes, text, cx)).detach();
                made
            };
            let name = field(oni_i18n::marked("Roll name"), Writes::Name, cx);
            let (body, lens) = (field(oni_i18n::marked("e.g. Leica M6"), Writes::Body, cx), field(oni_i18n::marked("e.g. Summicron 35mm f/2"), Writes::Lens, cx));
            let date = [field(oni_i18n::marked("Month"), Writes::Date, cx), field(oni_i18n::marked("Day"), Writes::Date, cx), field(oni_i18n::marked("Year"), Writes::Date, cx)];
            let look = |f: &Entity<Field>, look: Look, cx: &mut Context<Self>| f.update(cx, |f, _| f.look = look);
            look(&name, Look::Title, cx);
            for (f, l) in [(&body, Look::Menu), (&lens, Look::Menu), (&date[0], Look::Bare), (&date[1], Look::Bare), (&date[2], Look::Bare)] {
                look(f, l, cx);
            }
            self.gallery.sides.info = Some(Info { folder: folder.clone(), name, body, lens, date, captured, named: None, marker: None, mode });
        }
        let Some((film, _)) = self.roll_shown() else { return };
        let Some(info) = self.gallery.sides.info.as_ref() else { return };
        let hold = |f: &Entity<Field>, text: &str, cx: &mut Context<Self>| f.update(cx, |f, cx| f.hold(text, window, cx));
        hold(&info.name, &film.name, cx);
        hold(&info.body, film.camera_body.as_deref().unwrap_or_default(), cx);
        hold(&info.lens, film.lens.as_deref().unwrap_or_default(), cx);
        for (f, text) in info.date.iter().zip(shown_date(&film, info.captured)) {
            hold(f, &text, cx);
        }
    }

    /// What a quit or a close would lose written: the fields' text not yet committed, then the store's last writes.
    /// The typing committed and the open photo's edits written; the disk's refusal, if any.
    pub fn closing(&mut self, cx: &mut Context<Self>) -> Option<String> {
        self.commit_typing(cx);
        let failure = self.store.flush();
        self.close_draft(cx);
        // The sweep stopped within one file and joined, or left to the exit past two seconds.
        drop(self.migrating.take_sweep());
        failure
    }

    /// The fields' text typed and not yet committed, written as their commits would.
    fn commit_typing(&mut self, cx: &mut Context<Self>) {
        let taken = |f: &Entity<Field>, cx: &mut Context<Self>| f.update(cx, |f, _| f.take_typed());
        if let Some(i) = self.gallery.sides.info.as_ref() {
            let fields = [(i.name.clone(), Writes::Name), (i.body.clone(), Writes::Body), (i.lens.clone(), Writes::Lens)];
            let date = i.date.clone();
            for (f, writes) in fields {
                taken(&f, cx).inspect(|text| self.info_committed(writes, text, cx));
            }
            let dated: Vec<_> = date.iter().map(|f| taken(f, cx)).collect();
            if dated.iter().any(Option::is_some) {
                self.info_committed(Writes::Date, "", cx);
            }
        }
        if let Some((id, f)) = self.projects.renaming.clone() {
            taken(&f, cx).inspect(|text| self.renamed(id, text.trim().to_string(), cx));
        }
    }

    /// A field committed: the roll it shows written, one step where it changes it, on the folder's marker, or on every
    /// photo where they alone name it.
    fn info_committed(&mut self, writes: Writes, text: &str, cx: &mut Context<Self>) {
        let Some((roll, marked)) = self.roll_shown() else { return };
        let Some(info) = self.gallery.sides.info.as_ref() else { return };
        let folder = info.folder.clone();
        let (mut film, wanted) = (roll.clone(), text.trim().to_string());
        let label = match writes {
            Writes::Name => {
                // An empty name keeps the one the roll has.
                if !wanted.is_empty() {
                    film.name = wanted;
                }
                tr("Rename Roll")
            }
            Writes::Body => {
                film.camera_body = (!wanted.is_empty()).then_some(wanted);
                tr("Set Camera Body")
            }
            Writes::Lens => {
                film.lens = (!wanted.is_empty()).then_some(wanted);
                tr("Set Lens")
            }
            Writes::Stock => {
                film.stock = Some(wanted);
                tr("Set Film Stock")
            }
            Writes::Date => {
                let typed = info.date.each_ref().map(|f| f.read(cx).text().to_string());
                film.shot_date = spelled(typed.each_ref().map(String::as_str)).or(roll.shot_date);
                tr("Set Shot Date")
            }
            Writes::Undated => {
                film.shot_date = None;
                tr("Clear Shot Date")
            }
        };
        if film != roll && marked {
            let marker = Marker { before: folders::roll(&folder), folder, after: Some(film) };
            self.store.lay_roll(&[], Some(marker), |_| {}, label);
        } else if film != roll {
            let photos = self.members(&folder);
            for p in &photos {
                self.gallery.gear.entry(p.clone()).and_modify(|e| e.film = Some(film.clone()));
            }
            self.store.lay_roll(&photos, None, move |s| s.film = Some(film.clone()), label);
            self.info_stale();
        }
        cx.notify();
    }

    /// The field `which` names, for the scripts: name, body, lens, month, day or year.
    pub fn info_field(&self, which: &str) -> Option<Entity<Field>> {
        let i = self.gallery.sides.info.as_ref()?;
        Some(match which {
            "name" => &i.name,
            "body" => &i.body,
            "lens" => &i.lens,
            "month" => &i.date[0],
            "day" => &i.date[1],
            _ => &i.date[2],
        }.clone())
    }

    /// A field typed and committed by a script.
    pub fn type_info(&mut self, which: &str, text: &str, cx: &mut Context<Self>) {
        if let Some(field) = self.info_field(which) {
            field.update(cx, |f, cx| f.typed(text, cx));
        }
    }

    /// The column: the roll's name as its title, then its film stock, shot date, body and lens, each a section that folds.
    pub fn info_column(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let info = self.gallery.sides.info.as_ref()?;
        let film = self.info_film()?;
        let [month, day, year] = info.date.clone();
        let slash = || div().text_color(c(theme::TEXT_TERTIARY)).child("/");
        let date = div().h(px(32.0)).px(px(theme::SPACE_MD)).flex().items_center().gap(px(theme::SPACE_XS)).rounded(theme::radius_card()).bg(c(theme::CANVAS));
        let date = date.child(div().w(px(28.0)).child(month)).child(slash()).child(div().w(px(28.0)).child(day)).child(slash()).child(div().w(px(46.0)).child(year));
        let first = film.shot_date.is_none() && info.captured.is_some();
        let note = div().text_size(px(theme::LABEL_SIZE)).line_height(px(theme::LABEL_LINE)).text_color(c(theme::TEXT_SECONDARY)).child(tr("Default, from this roll's first photo"));
        let clear = film.shot_date.is_some().then(|| {
            let key = ds::mini("info-date-clear", Some("history"), None, true).told(tr("Clear Shot Date"));
            key.on_click(cx.listener(|this, _e, _w, cx| this.info_committed(Writes::Undated, "", cx)))
        });
        let row = div().flex().items_center().gap(px(theme::SPACE_SM)).child(date).children(clear);
        let date = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(row).when(first, |d| d.child(note));
        let chevron = || div().absolute().right(px(theme::SPACE_MD)).top(px(10.0)).child(icon("chevron-down", theme::CHEVRON, theme::TEXT_TERTIARY));
        let well = |f: &Entity<Field>| div().relative().child(f.clone()).child(chevron());
        let column = div().id("info").w(px(theme::PANEL_WIDTH)).flex_none().h_full().overflow_y_scroll().flex().flex_col().bg(c(theme::PANEL));
        // The title field's own inset brings its text onto the column's edge.
        let title = div().px(px(theme::SPACE_MD - theme::SPACE_XS)).py(px(theme::SPACE_SM + theme::SPACE_XS)).child(info.name.clone());
        let column = column.child(title);
        let sections = [
            ("Film Stock", "info.stock", self.roll_stock(&film, info.mode, cx).into_any_element()),
            (oni_i18n::marked("Shot Date"), "info.date", date.into_any_element()),
            (oni_i18n::marked("Camera Body"), "info.body", well(&info.body).into_any_element()),
            (oni_i18n::marked("Lens"), "info.lens", well(&info.lens).into_any_element()),
        ];
        Some(column.children(sections.into_iter().map(|(name, key, body)| self.info_section(name, key, body, cx))).into_any_element())
    }

    /// A section of the column: its head folds it, its "?" tells what it is for.
    pub(crate) fn info_section(&self, name: &'static str, key: &'static str, body: AnyElement, cx: &Context<Self>) -> AnyElement {
        let open = !self.block_folded(key);
        let help = crate::help::notes::mark(format!("help-{key}"), name, Some("archive"));
        let head = ds::section_head(key, tr(name), Some(open)).children(help).on_click(cx.listener(move |this, _e, _w, cx| this.fold(key, cx)));
        let section = div().flex().flex_col().p(px(theme::SPACE_MD)).border_t_1().border_color(c(theme::SEPARATOR)).child(head);
        section.when(open, |d| d.child(div().pt(px(theme::SPACE_SM)).child(body))).into_any_element()
    }

    /// The roll's stock on its card: the one a hand picked, else its first photo's film type's default, said so;
    /// Change lists the stocks that type takes.
    pub(crate) fn roll_stock(&self, film: &Film, mode: Option<ConversionMode>, cx: &Context<Self>) -> impl IntoElement {
        use oni_settings::film::{default_stock_id, film_stock};
        let fallback = mode.and_then(|m| film_stock(default_stock_id(m)));
        let (kind, said) = match (film_stock(film.stock.as_deref()), fallback, mode) {
            (Some(k), _, _) => (Some(k), k.brand.to_string()),
            (None, Some(k), Some(m)) => (Some(k), oni_i18n::tr!("Default, from this roll's {mode} mode", mode = crate::prepare::mode_name(m))),
            _ => (None, tr("No film stock set").to_string()),
        };
        let canister = div().size(px(32.0)).flex_none().children(kind.map(|k| crate::ds::canisters::icon(k.id, 32.0)));
        let name = div().text_size(px(theme::LABEL_SIZE)).line_height(px(theme::LABEL_LINE)).text_color(c(theme::TEXT)).truncate();
        let name = name.child(kind.as_ref().map(crate::prepare::named).unwrap_or_default());
        let said = div().text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE)).text_color(c(theme::TEXT_TERTIARY)).truncate().child(said);
        let change = ds::mini("info-stock-change", None, Some(tr("Change").into()), true).h(px(32.0)).px(px(theme::SPACE_MD)).text_size(px(theme::LABEL_SIZE));
        let pick: crate::prepare::Pick = |this, id, cx| this.info_committed(Writes::Stock, id, cx);
        let change = change.on_click(cx.listener(move |this, _e, w, cx| this.toggle_stocks(ROLL_STOCKS, pick, w, cx)));
        let words = div().flex_1().min_w_0().flex().flex_col().child(name).child(said);
        let card = div().flex().items_center().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_SM)).rounded(theme::radius_card()).border_1().border_color(c(theme::SEPARATOR));
        let listed = (self.listing == Some(ROLL_STOCKS)).then(|| {
            let offered = crate::prepare::offered(mode.unwrap_or(ConversionMode::Negative));
            self.stock_rows("info-stock", offered, kind.map(|k| k.id), |this, id, cx| this.info_committed(Writes::Stock, id, cx), cx)
        });
        div().flex().flex_col().gap(px(theme::SPACE_SM)).child(card.child(canister).child(words).child(change)).children(listed)
    }
}
