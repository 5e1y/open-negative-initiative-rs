//! The gallery's Info column, as the app's sidebar shows a roll: its name, film stock, shot date, camera body and lens,
//! each written on the roll as one step the keys take back, as Return or the focus leaving commits it.

use crate::field::{Committed, Field};
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, Entity, SharedString, Window, div, prelude::*, px};
use oni_i18n::tr;
use oni_library::folders;
use oni_library::history::Marker;
use oni_settings::{Date, Film};
use std::path::Path;

/// What a field of the column writes on the roll.
#[derive(Clone, Copy)]
enum Writes {
    Name,
    Body,
    Lens,
    Date,
}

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

/// The film `photos` all name, as their sidecars keep it; none where one names none or another.
fn named(photos: &[String]) -> Option<Film> {
    let film = |p: &String| oni_settings::sidecar::read(Path::new(p), oni_decode::decodes_via_mosaic(Path::new(p))).ok().and_then(|l| l.settings.film);
    let mut films = photos.iter().map(film);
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
        folders::parent(&self.paths[0])
    }

    /// The folder's photos the gallery shows, those in the ONI Trash left out.
    fn members(&self, folder: &str) -> Vec<String> {
        self.paths.iter().filter(|p| folders::parent(p) == folder && !self.trashed.contains(*p)).cloned().collect()
    }

    /// The roll the column shows, as the app reads it: the folder's marker, else the film its photos all name, else
    /// one named after the folder; true where a marker holds it or will.
    pub fn roll_shown(&mut self) -> Option<(Film, bool)> {
        let written = self.store.marked.take();
        let info = self.sides.info.as_mut()?;
        let folder = info.folder.clone();
        if let Some((_, film)) = written.filter(|(at, _)| *at == folder) {
            info.marker = Some(film);
        }
        if let Some(film) = info.marker.get_or_insert_with(|| folders::roll(&folder)).clone() {
            return Some((film, true));
        }
        let members = self.members(&folder);
        let info = self.sides.info.as_mut()?;
        let named = info.named.get_or_insert_with(|| named(&members)).clone();
        Some(named.map_or_else(|| (Film::new(&folders::name(&folder)), true), |film| (film, false)))
    }

    /// The film the photos name and the folder's marker read again, as a step or another app may have moved them.
    pub fn info_stale(&mut self) {
        if let Some(info) = self.sides.info.as_mut() {
            (info.named, info.marker) = (None, None);
        }
    }

    /// The fields made for the folder shown, or laid anew on what its roll holds.
    pub fn lay_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.folder();
        if self.sides.info.as_ref().is_none_or(|i| i.folder != folder) {
            let captured = oni_library::relink::stamp(std::path::Path::new(&self.paths[0])).and_then(|s| s.captured_at);
            let mut field = |placeholder: &'static str, writes: Writes, cx: &mut Context<Self>| {
                let made = cx.new(|cx| Field::new("", SharedString::from(tr(placeholder).to_string()), window, cx));
                cx.subscribe(&made, move |this, _f, Committed(text), cx| this.info_committed(writes, text, cx)).detach();
                made
            };
            let (name, body, lens) = (field("Roll name", Writes::Name, cx), field("e.g. Leica M6", Writes::Body, cx), field("e.g. Summicron 35mm f/2", Writes::Lens, cx));
            let date = [field("Month", Writes::Date, cx), field("Day", Writes::Date, cx), field("Year", Writes::Date, cx)];
            self.sides.info = Some(Info { folder: folder.clone(), name, body, lens, date, captured, named: None, marker: None });
        }
        let Some((film, _)) = self.roll_shown() else { return };
        let Some(info) = self.sides.info.as_ref() else { return };
        let hold = |f: &Entity<Field>, text: &str, cx: &mut Context<Self>| f.update(cx, |f, cx| f.hold(text, window, cx));
        hold(&info.name, &film.name, cx);
        hold(&info.body, film.camera_body.as_deref().unwrap_or_default(), cx);
        hold(&info.lens, film.lens.as_deref().unwrap_or_default(), cx);
        for (f, text) in info.date.iter().zip(shown_date(&film, info.captured)) {
            hold(f, &text, cx);
        }
    }

    /// What a quit or a close would lose written: the fields' text not yet committed, then the store's last writes.
    pub fn closing(&mut self, cx: &mut Context<Self>) {
        self.commit_typing(cx);
        self.store.flush();
    }

    /// The fields' text typed and not yet committed, written as their commits would.
    fn commit_typing(&mut self, cx: &mut Context<Self>) {
        let taken = |f: &Entity<Field>, cx: &mut Context<Self>| f.update(cx, |f, _| f.take_typed());
        if let Some(i) = self.sides.info.as_ref() {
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
        let Some(info) = self.sides.info.as_ref() else { return };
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
            Writes::Date => {
                let typed = info.date.each_ref().map(|f| f.read(cx).text().to_string());
                film.shot_date = spelled(typed.each_ref().map(String::as_str)).or(roll.shot_date);
                tr("Set Shot Date")
            }
        };
        if film != roll && marked {
            let marker = Marker { before: folders::roll(&folder), folder, after: Some(film) };
            self.store.lay_roll(&[], Some(marker), |_| {}, label);
        } else if film != roll {
            let photos = self.members(&folder);
            self.store.lay_roll(&photos, None, move |s| s.film = Some(film.clone()), label);
            self.info_stale();
        }
        cx.notify();
    }

    /// The field `which` names, for the scripts: name, body, lens, month, day or year.
    pub fn info_field(&self, which: &str) -> Option<Entity<Field>> {
        let i = self.sides.info.as_ref()?;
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

    /// The column: the roll's name, its film stock, then its shot date, body and lens, each under its label.
    pub fn info_column(&self) -> Option<AnyElement> {
        let info = self.sides.info.as_ref()?;
        // `lay_info` has read the photos' film before any frame draws the column.
        let film = folders::roll(&info.folder).or_else(|| info.named.clone().flatten()).unwrap_or_else(|| Film::new(&folders::name(&info.folder)));
        let label = |t: &'static str| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(tr(t).to_string());
        let help = |t: &'static str| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(tr(t).to_string());
        let stock = oni_settings::film::film_stock(film.stock.as_deref()).map(|k| if k.generic { tr(k.display_name).to_string() } else { k.display_name.to_string() });
        let stock = stock.unwrap_or_else(|| tr("No film stock set").to_string());
        let block = |d: gpui::Div| d.flex().flex_col().gap(px(theme::SPACE_XS));
        let date = div().flex().gap(px(theme::SPACE_XS)).children(info.date.iter().map(|f| div().flex_1().child(f.clone())));
        let column = div().w(px(theme::PANEL_WIDTH)).flex_none().h_full().flex().flex_col().gap(px(theme::SPACE_MD)).p(px(theme::SPACE_MD));
        let column = column.bg(c(theme::PANEL)).border_l_1().border_color(c(theme::SEPARATOR));
        Some(
            column
                .child(block(div()).child(label("Roll name")).child(info.name.clone()))
                .child(block(div()).child(label("Film Stock")).child(div().text_size(px(theme::BODY_SIZE)).text_color(c(theme::TEXT)).child(stock)))
                .child(block(div()).child(label("Shot Date")).child(date).child(help("When the roll was shot, for your archive. A photo's own capture date never changes.")))
                .child(block(div()).child(label("Camera Body")).child(info.body.clone()))
                .child(block(div()).child(label("Lens")).child(info.lens.clone()))
                .into_any_element(),
        )
    }
}
