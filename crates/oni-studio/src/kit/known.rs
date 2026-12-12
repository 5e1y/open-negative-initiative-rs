//! The known fields, the gallery Info's body and lens and an export line's camera, lens and speed: a body's or a lens's
//! list offers the Kit's pieces, the names typed before and The Lens DB's search, and a name given joins the collection.

use crate::ds::geom;
use crate::ds::known_field::{Card, Offer, disc_of, known_field};
use crate::ds::text_field::{Field, lines::Lead};
use crate::export::line::LINE;
use crate::kit::view::tldb_disc;
use crate::studio::Studio;
use gpui::{AnyElement, Context, Entity, Focusable, IntoElement, ParentElement, SharedString, Styled, Window, div};
use std::rc::Rc;
use oni_engine::kit::words;
use oni_i18n::{tr, trn};
use oni_library::collection::Gear;
use oni_tldb::Kind;

/// Where a known field stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KnownAt {
    /// The gallery Info's field of the roll's body or lens.
    Info(Kind),
    /// Field `i` of `LINE` on the export's line `at`.
    Line(usize, usize),
}

impl KnownAt {
    /// The gear it names, none for a line's speed.
    pub fn kind(self) -> Option<Kind> {
        match self {
            KnownAt::Info(kind) => Some(kind),
            KnownAt::Line(_, i) => match LINE.get(i) {
                Some(&"camera") => Some(Kind::Camera),
                Some(&"lens") => Some(Kind::Lens),
                _ => None,
            },
        }
    }

    /// Its name, its face's probe and a script's: `known-info-body`, `known-info-lens`, `known-line-<at>-<field>`.
    pub fn id(self) -> String {
        match self {
            KnownAt::Info(Kind::Camera) => "known-info-body".into(),
            KnownAt::Info(_) => "known-info-lens".into(),
            KnownAt::Line(at, i) => format!("known-line-{at}-{}", LINE.get(i).unwrap_or(&"")),
        }
    }

    /// The field `id` names.
    pub fn named(id: &str) -> Option<KnownAt> {
        match id {
            "known-info-body" => Some(KnownAt::Info(Kind::Camera)),
            "known-info-lens" => Some(KnownAt::Info(Kind::Lens)),
            _ => {
                let (at, field) = id.strip_prefix("known-line-")?.split_once('-')?;
                Some(KnownAt::Line(at.parse().ok()?, LINE.iter().position(|f| *f == field)?))
            }
        }
    }
}

/// `name` used, trimmed, first in its list; one spelt alike but for its case is the same piece, spelt as last given.
/// Whether the list changed.
pub fn noted(list: &mut Vec<String>, name: &str) -> bool {
    let name = name.trim();
    if name.is_empty() || list.first().is_some_and(|first| first == name) {
        return false;
    }
    list.retain(|kept| kept.to_lowercase() != name.to_lowercase());
    list.insert(0, name.to_string());
    true
}

/// Each body a roll's sidecars name, the one on the most photos first, then by name; none while the index holds no
/// photo, so a launch before any folder was read takes nothing in yet.
pub fn rolls_bodies(entries: &[oni_library::Entry]) -> Option<Vec<String>> {
    if entries.is_empty() {
        return None;
    }
    let mut photos: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for body in entries.iter().filter_map(|e| e.film.as_ref()?.camera_body.as_deref()).map(str::trim).filter(|b| !b.is_empty()) {
        *photos.entry(body).or_default() += 1;
    }
    let mut bodies: Vec<(&str, usize)> = photos.into_iter().collect();
    bodies.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    Some(bodies.into_iter().map(|(body, _)| body.to_string()).collect())
}

/// `names` known elsewhere, trimmed, each one `list` lacks whatever its case added after the names it keeps.
pub fn taken_in(list: &mut Vec<String>, names: &[String]) {
    for name in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        if !list.iter().any(|kept| kept.to_lowercase() == name.to_lowercase()) {
            list.push(name.to_string());
        }
    }
}

impl Studio {
    /// The field `at` on its face, its list dropped while it has the keys or the search it opened has just closed.
    pub fn known_field(&self, at: KnownAt, field: Entity<Field>, cx: &Context<Self>) -> AnyElement {
        let open = self.kit.dropped.filter(|(d, _)| *d == at).map(|(_, serial)| serial);
        let help = if at.kind().is_some() { tr("Pick From Your Kit") } else { tr("Every film speed, or type your own") };
        let known = known_field(at.id(), field, self.known_offer(at)).open(open).help(help);
        let known = known.on_drop(cx.listener(move |this, _: &(), window, cx| this.known_drop(at, window, cx)));
        let known = known.on_close(cx.listener(move |this, _: &(), _w, cx| this.known_left(at, cx)));
        let known = known.on_pick(cx.listener(move |this, name: &SharedString, window, cx| this.known_pick(at, name, window, cx)));
        match at.kind() {
            Some(_) => known.disc(tldb_disc()).on_search(cx.listener(move |this, _: &(), window, cx| this.known_search(at, window, cx))),
            None => known,
        }
        .into_any_element()
    }

    /// What `at`'s list offers: a body's or a lens's pieces of the Kit, then the names typed in ONI the Kit holds no
    /// piece for, the last given first; a speed's, every film speed.
    pub fn known_offer(&self, at: KnownAt) -> Offer {
        let Some(kind) = at.kind() else {
            return Offer { names: oni_engine::export::film_speeds().into_iter().map(SharedString::from).collect(), ..Offer::default() };
        };
        let default = self.kit.default_of(kind);
        let counted = |p: &oni_tldb::Piece| {
            let counts = self.kit.counts.as_ref()?;
            let n = if kind == Kind::Camera { counts.body(&p.name) } else { counts.lens(&p.name) };
            Some(SharedString::from(trn("{n} photo", "{n} photos", n as u64)))
        };
        let card = |p: &oni_tldb::Piece| Card {
            name: p.name.clone().into(),
            badge: (default.as_deref() == Some(p.name.as_str())).then(|| tr("Default").into()),
            detail: words::detail(p).into(),
            photos: counted(p),
        };
        let typed = if kind == Kind::Camera { &self.kit.collection.bodies } else { &self.kit.collection.lenses };
        let names = typed.iter().filter(|n| self.kit.kept.named(kind, n).is_none()).map(|n| SharedString::from(n.clone())).collect();
        let none = match kind {
            Kind::Camera => (tr("No body yet"), tr("A body typed here joins your kit")),
            _ => (tr("No lens yet"), tr("A lens typed here joins your kit")),
        };
        let none = Some((none.0.into(), none.1.into()));
        Offer { cards: self.kit.kept.of(kind).map(card).collect(), names, none, search: Some(tr("Search on The Lens DB").into()) }
    }

    /// The field `at` stands for, once made.
    fn known_entity(&self, at: KnownAt) -> Option<Entity<Field>> {
        match at {
            KnownAt::Info(kind) => self.info_field(if kind == Kind::Camera { "body" } else { "lens" }),
            KnownAt::Line(line, i) => self.export.sheet.line.fields.get(line).and_then(|f| f.get(i)).cloned(),
        }
    }

    /// The list of `field`, made for `at`, dropped as it takes the keys and closed as it lets them go; the field laid
    /// before it there is watched no more.
    pub fn known_watch(&mut self, at: KnownAt, field: &Entity<Field>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(kind) = at.kind() {
            let (studio, probe) = (cx.entity().downgrade(), format!("{}-served", at.id()));
            // The words naming a piece of the Kit, The Lens DB's disc stands before them as on its card.
            let lead: Lead = Rc::new(move |text, cx| {
                studio.upgrade()?.read(cx).kit.kept.named(kind, text.trim())?;
                Some(div().relative().flex_none().child(disc_of(&tldb_disc())).child(geom::probe(probe.clone())).into_any_element())
            });
            field.update(cx, |f, _| f.lead = Some(lead));
        }
        let focus = field.focus_handle(cx);
        let taken = cx.on_focus(&focus, window, move |this, _w, cx| this.known_open(at, cx));
        let left = cx.on_blur(&focus, window, move |this, _w, cx| this.known_left(at, cx));
        self.kit.watched.retain(|(w, _)| *w != at);
        self.kit.watched.push((at, [taken, left]));
    }

    /// A press on the face or its chevron: the keys given to the field, its list dropped.
    pub fn known_drop(&mut self, at: KnownAt, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.known_entity(at) {
            window.focus(&field.focus_handle(cx), cx);
        }
        self.known_open(at, cx);
    }

    fn known_open(&mut self, at: KnownAt, cx: &mut Context<Self>) {
        if self.kit.dropped.is_some_and(|(d, _)| d == at) {
            return;
        }
        self.kit.openings += 1;
        self.kit.dropped = Some((at, self.kit.openings));
        cx.notify();
    }

    fn known_left(&mut self, at: KnownAt, cx: &mut Context<Self>) {
        if self.kit.dropped.is_some_and(|(d, _)| d == at) {
            self.kit.dropped = None;
            cx.notify();
        }
    }

    /// A card or a name picked: the field takes it and commits it as if typed, then lets the keys go.
    pub fn known_pick(&mut self, at: KnownAt, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.known_entity(at) else { return };
        field.update(cx, |f, cx| f.typed(name, cx));
        self.kit.dropped = None;
        window.blur(cx);
        cx.notify();
    }

    /// The Lens DB's search over the window on the field's kind; the list drops again once the search closes.
    pub fn known_search(&mut self, at: KnownAt, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = at.kind() else { return };
        (self.kit.searched_from, self.kit.dropped) = (Some(at), None);
        self.kit_open_search(if kind == Kind::Camera { 1 } else { 2 }, window, cx);
    }

    /// The keys handed back to the field whose search has closed, its list dropped again.
    pub fn known_return(&mut self, at: KnownAt, cx: &mut Context<Self>) {
        let Some(field) = self.known_entity(at) else { return };
        self.known_open(at, cx);
        let focus = field.focus_handle(cx);
        // The window is the studio's own, held while this runs: it is reached once this update is over.
        cx.defer(move |cx| {
            if let Some(window) = cx.windows().first().copied() {
                let _ = window.update(cx, |_, window, cx| window.focus(&focus, cx));
            }
        });
    }

    /// A name a hand gave a body or a lens, first in its list, kept at once in the support folder's collection.
    pub fn kit_note(&mut self, gear: Gear, name: &str) {
        let list = if gear == Gear::Body { &mut self.kit.collection.bodies } else { &mut self.kit.collection.lenses };
        if noted(list, name) {
            self.kit_keep_collection();
        }
    }

    /// What a check reads of the list dropped: its field, its cards' and names' words, whether it says none is known
    /// and offers the search.
    pub fn known_state(&self) -> serde_json::Value {
        let Some((at, _)) = self.kit.dropped else { return serde_json::Value::Null };
        let offer = self.known_offer(at);
        let none = offer.cards.is_empty() && offer.names.is_empty() && offer.none.is_some();
        let cards: Vec<String> = offer.cards.iter().map(|c| c.name.to_string()).collect();
        let names: Vec<String> = offer.names.iter().map(SharedString::to_string).collect();
        serde_json::json!({ "dropped": at.id(), "cards": cards, "names": names, "none": none, "search": offer.search.is_some() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_given_comes_first_once_whatever_its_case() {
        let mut list = Vec::new();
        assert!(noted(&mut list, "Leica M6"));
        assert!(noted(&mut list, " Nikon FM2 "));
        assert_eq!(list, ["Nikon FM2", "Leica M6"], "the last given first, trimmed");
        assert!(noted(&mut list, "leica m6"));
        assert_eq!(list, ["leica m6", "Nikon FM2"], "one piece, spelt as last given, first again");
        assert!(!noted(&mut list, "leica m6"), "the first given again changes nothing");
        assert!(!noted(&mut list, "   "), "an empty name is no piece");
        // Twin: a name merely alike stays a piece of its own, where a match on its start would swallow it.
        assert!(noted(&mut list, "Leica M6 TTL"));
        assert_eq!(list.len(), 3, "{list:?}");
        assert_ne!(list, ["Leica M6 TTL", "Nikon FM2"]);
    }

    #[test]
    fn a_known_field_is_named_and_found_again_by_its_name() {
        let all = [KnownAt::Info(Kind::Camera), KnownAt::Info(Kind::Lens), KnownAt::Line(0, 1), KnownAt::Line(3, 2), KnownAt::Line(1, 4)];
        for at in all {
            assert_eq!(KnownAt::named(&at.id()), Some(at), "{}", at.id());
        }
        assert_eq!(KnownAt::Line(2, 1).id(), "known-line-2-camera");
        assert_eq!((KnownAt::Line(0, 1).kind(), KnownAt::Line(0, 2).kind(), KnownAt::Line(0, 4).kind()), (Some(Kind::Camera), Some(Kind::Lens), None));
        // Twin: a name no field bears finds none, where a loose reading would take the line's number for a field.
        assert_eq!(KnownAt::named("known-line-2-shutter"), None);
        assert_ne!(KnownAt::named("known-line-2-lens"), Some(KnownAt::Line(2, 1)));
    }

    /// A photo of the index whose sidecar's roll names `body`.
    fn photo(body: Option<&str>) -> oni_library::Entry {
        let mut e = oni_library::Entry::new("/r/a.tif", oni_settings::Date::now(), "f");
        e.film = body.map(|b| oni_settings::Film { camera_body: Some(b.into()), ..oni_settings::Film::new("Roll") });
        e
    }

    #[test]
    fn the_rolls_bodies_come_most_photos_first_and_none_before_any_photo() {
        assert_eq!(rolls_bodies(&[]), None, "an index with no photo takes nothing in yet");
        assert_eq!(rolls_bodies(&[photo(None)]), Some(Vec::new()), "an index whose rolls name no body takes in none, once");
        let read = [photo(Some("Pentax MX")), photo(Some(" Nikon F3 ")), photo(Some("Nikon F3")), photo(None), photo(Some("  "))];
        assert_eq!(rolls_bodies(&read).unwrap(), ["Nikon F3", "Pentax MX"], "trimmed, the body on two photos first");
        let tied = [photo(Some("Pentax MX")), photo(Some("Nikon F3"))];
        assert_eq!(rolls_bodies(&tied).unwrap(), ["Nikon F3", "Pentax MX"], "a tie by name");
        // Twin: the photos decide before the name, where a sort on the name alone would put the Nikon first.
        let counted = [photo(Some("Pentax MX")), photo(Some("Nikon F3")), photo(Some("Pentax MX"))];
        assert_eq!(rolls_bodies(&counted).unwrap(), ["Pentax MX", "Nikon F3"]);
        assert_ne!(rolls_bodies(&counted).unwrap(), ["Nikon F3", "Pentax MX"]);
    }

    #[test]
    fn names_taken_in_follow_the_kept_ones_and_never_twice() {
        let mut list = vec!["Leica M6".to_string()];
        taken_in(&mut list, &["leica m6".into(), " Nikon F3 ".into(), "  ".into(), "nikon f3".into()]);
        assert_eq!(list, ["Leica M6", "Nikon F3"], "a name kept keeps its place and its spelling");
        // Twin: taking in never puts a name first, where noting one would.
        let mut noted_list = vec!["Leica M6".to_string()];
        noted(&mut noted_list, "Nikon F3");
        assert_ne!(list, noted_list);
    }
}
