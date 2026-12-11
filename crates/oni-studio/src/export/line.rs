//! The open photo's line on the export's card: its file's name, then the camera, lens, film stock, speed
//! and date its EXIF carries, each typed or picked from its list, the artist and copyright under them; its cross folds
//! the card to a key, the name then standing under the picture.

use crate::ds;
use crate::ds::text_field::{Committed, Field};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{Context, Div, Entity, MouseButton, MouseDownEvent, SharedString, Window, div, prelude::*};
use crate::ds::theme::px;
use oni_engine::export::{Line, film_speeds, opening_line};
use oni_engine::export_card::{ARTIST, COPYRIGHT};
use oni_engine::preferences::Preferences;
use oni_i18n::tr;
use oni_settings::film::stocks;
use oni_tldb::Kind;

/// What each field of the line writes, in the card's order.
pub const LINE: [&str; 6] = ["name", "camera", "lens", "film", "iso", "date"];

/// The line read as the sheet opened on a photo, its fields, and whether the card is folded.
#[derive(Default)]
pub struct LineCard {
    pub line: Option<Line>,
    pub fields: Option<[Entity<Field>; 6]>,
    pub folded: bool,
}

impl Studio {
    /// The open photo's line as its sidecar and its scan give it, read as the sheet opens; none in the gallery.
    pub fn read_line(&mut self) {
        self.export.sheet.line.line = (self.editing && self.export.sheet.open).then(|| {
            let prefs = Preferences::load(&self.support);
            let (artist, copyright) = (prefs.string(ARTIST).unwrap_or_default(), prefs.string(COPYRIGHT).unwrap_or_default());
            opening_line(std::path::Path::new(self.path()), None, artist, copyright, &self.kit_defaults())
        });
    }

    /// The line's fields made once a window holds them, each laid on the line unless a hand types in it.
    pub fn lay_line(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.export.sheet.line.fields.is_none() {
            let holders = ["", oni_i18n::marked("e.g. Leica M6"), oni_i18n::marked("e.g. Summicron 50 mm"), oni_i18n::marked("Choose…"), oni_i18n::marked("e.g. 400"), oni_i18n::marked("e.g. 2026-09-05 10:00:00")];
            self.export.sheet.line.fields = Some(std::array::from_fn(|i| {
                let made = cx.new(|cx| Field::new("", SharedString::from(tr(holders[i]).to_string()), window, cx));
                let look = if (1..5).contains(&i) { crate::ds::text_field::lines::Look::Menu } else { crate::ds::text_field::lines::Look::Well };
                made.update(cx, |f, _| f.look = look);
                cx.subscribe(&made, move |this, _f, Committed(text), cx| this.line_typed(i, text, cx)).detach();
                made
            }));
        }
        let Some(m) = self.export.sheet.line.line.as_ref().map(|l| (l.row.name.clone(), l.row.metadata.clone())) else { return };
        let texts = [m.0, m.1.camera, m.1.lens, m.1.film, m.1.iso, oni_engine::export::shown_date(&m.1.date)];
        for (f, text) in self.export.sheet.line.fields.iter().flatten().zip(texts) {
            f.update(cx, |f, cx| f.hold(&text, window, cx));
        }
    }

    /// A field of the line committed: a stock only by a name the catalogue holds, a date only once it reads as one.
    pub fn line_typed(&mut self, i: usize, text: &str, cx: &mut Context<Self>) {
        let Some(line) = self.export.sheet.line.line.as_mut() else { return };
        let (m, t) = (&mut line.row.metadata, text.trim().to_string());
        match LINE[i] {
            "name" if !t.is_empty() => line.row.name = t,
            "camera" => m.camera = t,
            "lens" => m.lens = t,
            "iso" => m.iso = t,
            "date" => m.date = oni_settings::exif::date_of(&t).unwrap_or_else(|| m.date.clone()),
            "film" => match stocks().iter().find(|k| k.display_name.eq_ignore_ascii_case(&t)) {
                Some(kind) => line.pick_film(kind),
                None => m.film.clear(),
            },
            _ => {}
        }
        cx.notify();
    }

    /// The choices a field's chevron offers: the Kit's bodies or lenses, every film stock, every film speed.
    pub fn line_choices(&self, i: usize) -> Vec<String> {
        match LINE[i] {
            "camera" => self.kit.kept.of(Kind::Camera).map(|p| p.name.clone()).collect(),
            "lens" => self.kit.kept.of(Kind::Lens).map(|p| p.name.clone()).collect(),
            "film" => stocks().iter().map(|k| k.display_name.to_string()).collect(),
            "iso" => film_speeds(),
            _ => Vec::new(),
        }
    }

    /// The card left of the picture while the photo's line is read and the card unfolded.
    pub fn line_card(&self, cx: &Context<Self>) -> Option<Div> {
        let (fields, sheet) = (self.export.sheet.line.fields.as_ref()?, self.export.sheet.fields.as_ref()?);
        if self.export.sheet.line.line.is_none() || self.export.sheet.line.folded {
            return None;
        }
        let cross = ds::mini("exif-fold", Some("cross"), None, true).on_click(cx.listener(|this, _e, _w, cx| this.fold_line(true, cx)));
        let head = div().flex().items_center().justify_between().child(ds::note(tr("Name").to_string(), false)).child(cross);
        let row = |title: &str, field: AnyField| div().flex().flex_col().gap(px(theme::SPACE_XS)).child(ds::note(title.to_string(), false)).child(field);
        let picked = |i: usize| self.chevroned(i, fields[i].clone(), cx);
        let card = div().w(px(theme::FIELDS_WIDTH)).flex_none().p(px(theme::SPACE_SM)).flex().flex_col().gap(px(theme::SPACE_XS));
        let card = card.rounded(theme::radius_card()).bg(c(theme::PANEL)).child(div().flex().flex_col().gap(px(theme::SPACE_XS)).child(head));
        let card = card.child(self.named_field(fields[0].clone(), cx)).child(row(tr("Camera"), picked(1))).child(row(tr("Lens"), picked(2)));
        let card = card.child(row(tr("Film stock"), picked(3))).child(row(tr("ISO"), picked(4))).child(row(tr("Date"), fields[5].clone().into_any_element()));
        Some(card.child(row(tr("Artist"), sheet[2].clone().into_any_element())).child(row(tr("Copyright"), sheet[3].clone().into_any_element())))
    }

    /// The folded card's key, which opens it again.
    pub fn line_key(&self, cx: &Context<Self>) -> Option<Div> {
        (self.export.sheet.line.line.is_some() && self.export.sheet.line.folded).then(|| {
            let key = ds::mini("exif-unfold", Some("camera-rangefinder"), None, true).on_click(cx.listener(|this, _e, _w, cx| this.fold_line(false, cx)));
            div().h_full().flex().flex_col().justify_start().child(key)
        })
    }

    /// The file's name as its field shows it, the format's extension after it.
    pub fn named_field(&self, field: Entity<Field>, _cx: &Context<Self>) -> Div {
        let extension = format!(".{}", self.export_kept().format().file_extension());
        let suffix = div().absolute().right(px(theme::SPACE_SM)).top_0().bottom_0().flex().items_center().child(ds::note(extension, false));
        div().relative().w_full().child(field).child(suffix)
    }

    fn chevroned(&self, i: usize, field: Entity<Field>, cx: &Context<Self>) -> AnyField {
        let id = format!("line-{}", LINE[i]);
        let chevron = div().id(SharedString::from(id.clone())).absolute().right(px(theme::SPACE_MD)).top_0().bottom_0().flex().items_center();
        let chevron = chevron.cursor_pointer().child(crate::ds::icons::icon("chevron-down", theme::CHEVRON, theme::TEXT_SECONDARY)).child(crate::ds::geom::probe(id));
        let chevron = chevron.on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
            cx.stop_propagation();
            this.line_menu(i, e.position, cx);
        }));
        div().relative().w_full().child(field).child(chevron).into_any_element()
    }

    pub fn fold_line(&mut self, folded: bool, cx: &mut Context<Self>) {
        self.export.sheet.line.folded = folded;
        cx.notify();
    }
}

type AnyField = gpui::AnyElement;
