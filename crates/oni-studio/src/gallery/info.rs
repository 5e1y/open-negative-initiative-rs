//! The gallery's Info column: its name, film stock, shot date, camera body and lens,
//! each written on the roll as one step the keys take back, as Return or the focus leaving commits it.

use crate::ds::{self, Told};
use crate::ds::text_field::{Committed, Field};
use crate::ds::text_field::lines::Look;
use crate::kit::known::KnownAt;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Entity, SharedString, Window, div, prelude::*};
use crate::ds::theme::px;
use oni_i18n::tr;
use oni_library::collection::Gear;
use oni_library::folders;
use oni_library::history::Marker;
use oni_settings::{ConversionMode, Date, Film};
use oni_tldb::Kind;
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
        // The film its photos name is read once a roll, as every frame lays the column.
        let named = match info.named.clone() {
            Some(named) => named,
            None => {
                let members = self.members(&folder);
                let gallery = &mut self.gallery;
                gallery.sides.info.as_mut()?.named.insert(named(&members, &gallery.gear)).clone()
            }
        };
        Some(named.map_or_else(|| (Film::new(&folders::name(&folder)), true), |film| (film, false)))
    }

    /// The roll `roll_shown` last read: `lay_info` reads the marker and the photos' film before any frame draws it.
    pub(crate) fn info_film(&self) -> Option<Film> {
        let info = self.gallery.sides.info.as_ref()?;
        let marked = info.marker.clone().flatten();
        Some(marked.or_else(|| info.named.clone().flatten()).unwrap_or_else(|| Film::new(&folders::name(&info.folder))))
    }

    /// The film type of the folder's first photo as its sidecar was last read, which names the stock a roll without one
    /// of its own takes; a Prepare that turns the roll digital moves it.
    fn info_mode(&self, folder: &str) -> Option<ConversionMode> {
        let first = self.paths.iter().find(|p| folders::parent(p) == folder).or(self.paths.first())?;
        self.gallery.gear.get(first).and_then(|e| e.mode)
    }

    /// The film the photos name and the folder's marker read again, as a step or another app may have moved them.
    pub fn info_stale(&mut self) {
        if let Some(info) = self.gallery.sides.info.as_mut() {
            (info.named, info.marker) = (None, None);
        }
        self.gallery.sides.project.iter_mut().for_each(crate::gallery::side_column::ProjectInfo::stale);
    }

    /// Prepare's choices and the fields made for the roll shown, or laid anew on what its roll holds.
    pub fn lay_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prepare_on_roll(cx);
        let folder = self.folder();
        if self.gallery.sides.info.as_ref().is_none_or(|i| i.folder != folder) {
            let first = Path::new(self.paths.iter().find(|p| folders::parent(p) == folder).unwrap_or(&self.paths[0]));
            let captured = oni_library::relink::stamp(first).and_then(|s| s.captured_at);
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
            self.known_watch(KnownAt::Info(Kind::Camera), &body, window, cx);
            self.known_watch(KnownAt::Info(Kind::Lens), &lens, window, cx);
            self.gallery.sides.info = Some(Info { folder: folder.clone(), name, body, lens, date, captured, named: None, marker: None });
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
    /// photo where they alone name it; a refusal said under the field's gesture.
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
                self.kit_note(Gear::Body, &wanted);
                film.camera_body = (!wanted.is_empty()).then_some(wanted);
                tr("Set Camera Body")
            }
            Writes::Lens => {
                self.kit_note(Gear::Lens, &wanted);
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
        let named = dyes_named(&film, &roll);
        if film != roll && marked {
            let members = if named.is_some() { self.members(&folder) } else { Vec::new() };
            let marker = Marker { before: folders::roll(&folder), folder, after: Some(film) };
            self.store.lay_roll(&members, Some(marker), move |s| oni_engine::prepare::dyed(s, named.as_deref()), label);
            self.failure_told(label);
        } else if film != roll {
            let photos = self.members(&folder);
            for p in &photos {
                self.gallery.gear.entry(p.clone()).and_modify(|e| e.film = Some(film.clone()));
            }
            let lay = move |s: &mut oni_settings::PipelineSettings| {
                s.film = Some(film.clone());
                oni_engine::prepare::dyed(s, named.as_deref());
            };
            self.store.lay_roll(&photos, None, lay, label);
            self.failure_told(label);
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

    /// A field typed and committed by a script; `stock` the roll's stock picked by its key.
    pub fn type_info(&mut self, which: &str, text: &str, cx: &mut Context<Self>) {
        if which == "stock" {
            return self.info_committed(Writes::Stock, text, cx);
        }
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
        let column = div().flex().flex_col();
        // The title field's own inset brings its text onto the column's edge.
        let title = div().px(px(theme::SPACE_MD - theme::SPACE_XS)).py(px(theme::SPACE_SM + theme::SPACE_XS)).child(info.name.clone());
        let column = column.child(title);
        // A digital roll was shot on no film: it names no stock.
        let mode = self.info_mode(&info.folder);
        let stock = (!mode.is_some_and(|m| m.is_digital())).then(|| ("Film Stock", "info.stock", self.roll_stock(&film, mode, cx).into_any_element()));
        let sections = stock.into_iter().chain([
            (oni_i18n::marked("Shot Date"), "info.date", date.into_any_element()),
            (oni_i18n::marked("Camera Body"), "info.body", self.known_field(KnownAt::Info(Kind::Camera), info.body.clone(), cx)),
            (oni_i18n::marked("Lens"), "info.lens", self.known_field(KnownAt::Info(Kind::Lens), info.lens.clone(), cx)),
        ]);
        let column = column.children(sections.map(|(name, key, body)| self.info_section(name, key, body, cx)));
        Some(ds::scroller::scrolled_on("info", column).w(px(theme::PANEL_WIDTH)).flex_none().h_full().bg(c(theme::PANEL)).into_any_element())
    }

    /// A section of the column: its head folds it, its "?" tells what it is for.
    pub(crate) fn info_section(&self, name: &'static str, key: &'static str, body: AnyElement, cx: &Context<Self>) -> AnyElement {
        let open = !self.block_folded(key);
        let help = crate::help::notes::mark(format!("help-{key}"), name, Some("archive"));
        let head = ds::section_head(key, tr(name), Some(open)).children(help).on_click(cx.listener(move |this, _e, _w, cx| this.fold(key, cx)));
        let section = div().relative().flex().flex_col().p(px(theme::SPACE_MD)).border_t_1().border_color(c(theme::SEPARATOR)).child(head);
        let section = section.child(ds::geom::probe(key));
        section.when(open, |d| d.child(div().pt(px(theme::SPACE_SM)).child(body))).into_any_element()
    }

    /// The roll's stock on its card: the one a hand picked, else its first photo's film type's default, said so;
    /// Change opens every stock that type takes on a sheet, or in the editor drops them under the card.
    pub(crate) fn roll_stock(&self, film: &Film, mode: Option<ConversionMode>, cx: &Context<Self>) -> impl IntoElement {
        use crate::editor::panel::stock_search;
        use oni_settings::film::{default_stock_id, film_stock};
        let fallback = mode.and_then(|m| film_stock(default_stock_id(m)));
        let own = film_stock(film.stock.as_deref());
        let (kind, said) = match (own, fallback, mode) {
            (Some(k), _, _) => (Some(k), oni_engine::stocks::shown_brand(&k).to_string()),
            (None, Some(k), Some(m)) => (Some(k), oni_i18n::tr!("Default, from this roll's {mode} mode", mode = crate::prepare::mode_name(m))),
            _ => (None, tr("No film stock set").to_string()),
        };
        let pick: crate::prepare::Pick = |this, id, cx| this.info_committed(Writes::Stock, id, cx);
        let (current, takes) = (own.map(|k| k.id), mode.unwrap_or(ConversionMode::Negative));
        let change = stock_search::change_key("info-stock-change", true).on_click(cx.listener(move |this, _e, w, cx| match this.editing {
            true => this.toggle_stocks(ROLL_STOCKS, pick, w, cx),
            false => this.open_stock_sheet(crate::prepare::offered(takes), current, pick, w, cx),
        }));
        let card = stock_search::hero(kind.map(|k| k.id), kind.as_ref().map(crate::prepare::named).unwrap_or_default(), said, change);
        let offered = if self.listing == Some(ROLL_STOCKS) { crate::prepare::offered(takes) } else { Vec::new() };
        self.stock_rows_under("info-stock", ROLL_STOCKS, Some(card.into_any_element()), offered, current, pick, cx)
    }
}

/// The stock whose scanned dyes a roll's frames take as `film` replaces `roll`, as Prepare writes them: one newly picked
/// that has them; none for the stock kept, a slide's or a black and white one's, which writes no frame.
fn dyes_named(film: &Film, roll: &Film) -> Option<String> {
    film.stock.clone().filter(|k| film.stock != roll.stock && oni_settings::dyes::dye_set(k).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_stock_picked_names_its_dyes_on_the_frames_and_nothing_else_does() {
        let roll = Film::new("Roll");
        let portra = Film { stock: Some("kodak-portra".into()), ..roll.clone() };
        assert_eq!(dyes_named(&portra, &roll).as_deref(), Some("kodak-portra"));
        let mut s = oni_settings::PipelineSettings::rest(ConversionMode::Negative, true);
        oni_engine::prepare::dyed(&mut s, dyes_named(&portra, &roll).as_deref());
        assert_eq!(s.dye_set, oni_settings::DyeSet::of("kodak-portra-400"), "the frame takes Prepare's dyes");
        // Twins: the stock kept, a slide's and a key no file defines write no dyes.
        assert_eq!(dyes_named(&portra, &portra), None);
        assert_eq!(dyes_named(&Film { stock: Some("fujifilm-velvia50".into()), ..roll.clone() }, &roll), None);
        assert_eq!(dyes_named(&Film { stock: Some("kodak-portra-900".into()), ..roll.clone() }, &roll), None);
    }
}
