//! The export's card: a line per photo, its EXIF's card or key left of its picture, its name and its pixels under it;
//! a lone photo stands in the middle of the room, several start from the top; on a contact sheet, the sheet itself.

use crate::ds::text_field::Field;
use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told, motion};
use crate::editor::canvas::pictures::{Ask, Look, Shows, Slot};
use crate::export::line::LINE;
use crate::kit::known::KnownAt;
use crate::studio::Studio;
use gpui::{AnyElement, Bounds, Context, Div, Entity, MouseButton, MouseDownEvent, ObjectFit, Pixels, SharedString, div, img, prelude::*};
use oni_i18n::tr;

/// A frame's shape before its pixels are known, 3:2's.
const UNKNOWN: f32 = 1.5;

/// The room a line's picture takes in a column `room` wide and high: the width the EXIF's card or key leaves beside it,
/// the height its name's row leaves under it.
pub fn picture_room(room: (f32, f32), folded: bool) -> (f32, f32) {
    let beside = if folded { theme::MINI_KEY } else { theme::FIELDS_WIDTH };
    (room.0 - 2.0 * theme::SPACE_LG - beside - theme::SPACE_MD, room.1 - 2.0 * theme::SPACE_LG - theme::NAME_ROW - theme::SPACE_SM)
}

/// A picture's height and the width it shows at: its shape as tall as the room lets, never under the floor, so the list
/// never jumps as a shape lands.
pub fn picture_box(room: (f32, f32), aspect: f32) -> (f32, f32) {
    let tall = room.1.min(room.0 / aspect).max(theme::PREVIEW_FLOOR);
    (tall.round(), room.0.min(tall * aspect).max(0.0).round())
}

impl Studio {
    /// The column inside the card, at the card's rest whatever its travel.
    pub(crate) fn export_column(&self, cx: &Context<Self>) -> Div {
        let room = ds::geom::get("export-lines").map_or((0.0, 0.0), |b| (f32::from(b.size.width), f32::from(b.size.height)));
        let column = div().p(px(theme::SPACE_LG)).flex().flex_col().gap(px(theme::SPACE_LG));
        // Drawn again once the room is measured, so the pictures never stay laid on a room they no longer have.
        let probe = ds::geom::anchor("export-lines");
        let body = if self.on_contact_sheet() {
            let inner = (room.0 - 2.0 * theme::SPACE_LG, room.1 - 2.0 * theme::SPACE_LG);
            div().relative().w_full().h(px(inner.1.max(0.0).round())).child(self.sheet_preview(inner)).into_any_element()
        } else {
            let (lone, room) = (self.export.sheet.line.paths.len() == 1, picture_room(room, self.export.sheet.line.folded));
            let slots = self.line_slots(room, cx);
            let lines = slots.into_iter().enumerate().map(|(at, slot)| self.export_line(at, room, slot, cx));
            let lines = column.when(lone, |d| d.justify_center()).children(lines);
            let scale = crate::editor::canvas::scale_probe();
            return div().relative().size_full().child(probe).child(scale).child(ds::scroller::scrolled_on("export-photos", lines).size_full());
        };
        div().relative().size_full().child(probe).child(ds::scroller::scrolled_on("export-photos", column.child(body)).size_full())
    }

    /// Line `at`: the EXIF's key or card, then the picture over its name's row.
    fn export_line(&self, at: usize, room: (f32, f32), slot: Option<Slot>, cx: &Context<Self>) -> Div {
        let l = &self.export.sheet.line;
        let aspect = l.sizes.get(at).copied().flatten().filter(|(w, h)| *w > 0.0 && *h > 0.0).map_or(UNKNOWN, |(w, h)| (w / h) as f32);
        let (tall, shown) = picture_box(room, aspect);
        let fields = l.fields.get(at);
        let beside = match (l.folded, fields) {
            (true, _) => Some(self.exif_key(cx)),
            (false, Some(fields)) => Some(self.fields_card(at, fields, cx)),
            (false, None) => None,
        };
        // The lone photo's picture, where it flies in and out from.
        let lone = l.paths.len() == 1;
        if lone && matches!(slot, Some(Slot::Drawn(_) | Slot::Failed)) {
            self.lone_ready();
        }
        let picture = div().relative().w(px(shown)).h(px(tall)).flex_none().child(self.line_picture(at, slot));
        let picture = picture.when(lone, |d| d.child(ds::geom::probe(crate::export::flight::LONE)));
        let picture = div().relative().w(px(room.0.max(0.0).round())).h(px(tall)).flex().justify_center().child(picture);
        let picture = picture.child(ds::geom::anchor(format!("export-line-{at}")));
        let size = l.sizes.get(at).copied().flatten().map(|(w, h)| oni_settings::geometry::pixel_label(self.export_kept().resize.output_size(w, h)));
        let caption = div().flex_1().min_w_0().flex().justify_center().text_color(c(theme::TEXT_SECONDARY)).child(size.unwrap_or_default());
        let named = (l.folded).then(|| fields.map(|f| self.frame_name(f[0].clone(), shown.min(theme::FIELDS_WIDTH)))).flatten();
        let inset = ((room.0 - shown) / 2.0).max(0.0).round();
        let row = div().h(px(theme::NAME_ROW)).px(px(inset)).flex().items_center().gap(px(theme::SPACE_MD)).children(named).child(caption);
        let stack = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(picture).child(row);
        div().flex().items_start().gap(px(theme::SPACE_MD)).children(beside).child(stack)
    }

    /// Each line's picture: those the column shows ask the render their export writes, at the size `room` shows it, and
    /// no other, so a list longer than the pictures kept settles; a line out of sight shows none.
    fn line_slots(&self, room: (f32, f32), cx: &Context<Self>) -> Vec<Option<Slot>> {
        let paths: Vec<String> = self.export.sheet.line.paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        let mut slots = vec![None; paths.len()];
        let Some(scale) = crate::editor::canvas::picture_scale() else { return slots };
        let room = (f64::from(room.0) * scale, f64::from(room.1) * scale, f64::from(theme::PREVIEW_FLOOR) * scale);
        let open = |path: &str| self.editing && oni_library::paths::normal(path) == oni_library::paths::normal(self.path());
        let look = |path: &String| match open(path) {
            true => Look { shows: Shows::Written(Some(self.settings().clone())), tile: None },
            false => Look { shows: Shows::Written(None), tile: self.gallery.tiles.get(path).map(|t| t.id) },
        };
        let laid = (0..paths.len()).map(|at| ds::geom::get(&format!("export-line-{at}")));
        let shown = shown_lines(ds::geom::get("export-lines"), laid);
        let asks: Vec<Ask> = shown.iter().map(|at| (paths[*at].clone(), look(&paths[*at]), room)).collect();
        for (at, slot) in shown.into_iter().zip(self.renderer.pictures.showing(&asks, cx)) {
            slots[at] = Some(slot);
        }
        slots
    }

    /// Line `at`'s picture on the canvas's ground: a sweep while it renders, the render fading in as it lands, or the word
    /// it never will.
    fn line_picture(&self, at: usize, slot: Option<Slot>) -> AnyElement {
        let key = format!("export-line:{}", self.export.sheet.line.paths.get(at).map(|p| p.to_string_lossy()).unwrap_or_default());
        let ground = div().size_full().relative().rounded(theme::radius_badge()).overflow_hidden().bg(c(theme::CANVAS));
        let ground = ground.flex().flex_col().items_center().justify_center().gap(px(theme::SPACE_XS));
        let come = motion::eased(&key, if matches!(slot, Some(Slot::Drawn(_))) { 1.0 } else { 0.0 }, motion::QUICK, motion::EASE_OUT);
        match slot {
            Some(Slot::Drawn(picture)) => {
                let picture = img(picture).size_full().object_fit(ObjectFit::Contain).opacity(come.at);
                ground.child(picture).children(come.frames()).into_any_element()
            }
            Some(Slot::Failed) => {
                let words = ds::caption(tr("could not be rendered")).text_color(c(theme::TEXT_TERTIARY));
                ground.child(ds::icons::icon("warning", theme::ICON, theme::TEXT_TERTIARY)).child(words).into_any_element()
            }
            Some(Slot::Drawing) => ground.child(div().w(px(theme::PROGRESS_WIDTH)).child(ds::progress_of(&key, -1.0))).into_any_element(),
            None => ground.into_any_element(),
        }
    }

    /// The key that opens the EXIF's card on every line.
    fn exif_key(&self, cx: &Context<Self>) -> Div {
        let key = ds::mini("exif-unfold", Some("camera-rangefinder"), None, true).told(tr("Show the EXIF"));
        div().flex_none().child(key.on_click(cx.listener(|this, _e, _w, cx| this.fold_line(false, cx))))
    }

    /// Line `at`'s card: its name, then the EXIF it will carry, each label over its field; its cross folds every card.
    fn fields_card(&self, at: usize, fields: &[Entity<Field>; 8], cx: &Context<Self>) -> Div {
        let cross = ds::mini(format!("exif-fold-{at}"), Some("cross"), None, true).told(tr("Hide the EXIF"));
        let cross = cross.on_click(cx.listener(|this, _e, _w, cx| this.fold_line(true, cx)));
        let head = div().flex().items_center().justify_between().child(ds::note(tr("Name").to_string(), false)).child(cross);
        let row = |title: &str, field: AnyElement| div().flex().flex_col().gap(px(theme::SPACE_XS)).child(ds::note(title.to_string(), false)).child(field);
        let picked = |i: usize| self.chevroned(at, i, fields[i].clone(), cx);
        let known = |i: usize| self.known_field(KnownAt::Line(at, i), fields[i].clone(), cx);
        let plain = |i: usize| fields[i].clone().into_any_element();
        let card = div().w(px(theme::FIELDS_WIDTH)).flex_none().p(px(theme::SPACE_SM)).flex().flex_col().gap(px(theme::SPACE_XS));
        let card = card.rounded(theme::radius_card()).bg(c(theme::PANEL)).child(head).child(self.named_field(fields[0].clone()));
        let card = card.child(row(tr("Camera"), known(1))).child(row(tr("Lens"), known(2))).child(row(tr("Film stock"), picked(3)));
        card.child(row(tr("ISO"), known(4))).child(row(tr("Date"), plain(5))).child(row(tr("Artist"), plain(6))).child(row(tr("Copyright"), plain(7)))
    }

    /// The file's name under its picture while the EXIF is folded, on a band of the card's ground.
    fn frame_name(&self, field: Entity<Field>, width: f32) -> Div {
        div().w(px(width)).flex_none().p(px(theme::SPACE_SM)).rounded(theme::radius_card()).bg(c(theme::PANEL)).child(self.named_field(field))
    }

    /// The file's name as its field shows it, the format's extension after it.
    fn named_field(&self, field: Entity<Field>) -> Div {
        let extension = format!(".{}", self.export_kept().format().file_extension());
        let suffix = div().absolute().right(px(theme::SPACE_SM)).top_0().bottom_0().flex().items_center().child(ds::note(extension, false));
        div().relative().w_full().child(field).child(suffix)
    }

    /// Field `i` of line `at` with its chevron, whose menu lists what the field may take.
    fn chevroned(&self, at: usize, i: usize, field: Entity<Field>, cx: &Context<Self>) -> AnyElement {
        let id = format!("line-{at}-{}", LINE[i]);
        let chevron = div().id(SharedString::from(id.clone())).absolute().right(px(theme::SPACE_MD)).top_0().bottom_0().flex().items_center();
        let chevron = chevron.cursor_pointer().child(ds::icons::icon("chevron-down", theme::CHEVRON, theme::TEXT_SECONDARY)).child(ds::geom::probe(id));
        let chevron = chevron.when(LINE[i] == "film", |d| d.told(tr("Every film stock, or type to find one")));
        let chevron = chevron.on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
            cx.stop_propagation();
            this.export.sheet.line.picking = at;
            this.line_menu(i, e.position, cx);
        }));
        div().relative().w_full().child(field).child(chevron).into_any_element()
    }
}

/// The lines whose bounds meet the column's, in order; none before the column is laid.
fn shown_lines(column: Option<Bounds<Pixels>>, lines: impl Iterator<Item = Option<Bounds<Pixels>>>) -> Vec<usize> {
    let Some(column) = column else { return Vec::new() };
    let meets = |b: Bounds<Pixels>| b.top() < column.bottom() && b.bottom() > column.top();
    lines.enumerate().filter(|(_, b)| b.is_some_and(meets)).map(|(at, _)| at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the lines the column shows ask their picture, a line laid nowhere yet none; twin: a line scrolled past the
    /// column's foot is not one of them.
    #[test]
    fn only_the_lines_the_column_shows_ask_their_picture() {
        let at = |top: f32, tall: f32| Some(Bounds::new(gpui::point(gpui::px(0.0), gpui::px(top)), gpui::size(gpui::px(100.0), gpui::px(tall))));
        let column = at(100.0, 500.0);
        let lines = [at(-300.0, 300.0), at(50.0, 300.0), at(400.0, 300.0), at(600.0, 300.0), None];
        assert_eq!(shown_lines(column, lines.into_iter()), [1, 2], "the line above, the one under the foot and one never laid ask none");
        assert!(shown_lines(None, lines.into_iter()).is_empty());
        assert!(!shown_lines(column, lines.into_iter()).contains(&3));
    }

    #[test]
    fn a_picture_fills_the_room_at_its_shape_and_never_falls_under_the_floor() {
        // A 3:2 frame in a wide room is as tall as the room, its width following its shape.
        assert_eq!(picture_box((1200.0, 600.0), 1.5), (600.0, 900.0));
        // A 2:3 frame in a narrow room fills the width's share of the height.
        assert_eq!(picture_box((300.0, 900.0), 2.0 / 3.0), (450.0, 300.0));
        // A room smaller than the floor keeps the floor's height, the width the room's.
        assert_eq!(picture_box((100.0, 50.0), 1.5), (theme::PREVIEW_FLOOR, 100.0));
        // Twin: a picture laid at the room's full width whatever its shape would overflow a narrow room's height.
        assert_ne!(picture_box((1200.0, 600.0), 1.5).1, 1200.0);
    }

    #[test]
    fn the_card_beside_a_picture_takes_its_width_from_the_room() {
        let (open, folded) = (picture_room((1000.0, 800.0), false), picture_room((1000.0, 800.0), true));
        assert_eq!(open, (1000.0 - 48.0 - theme::FIELDS_WIDTH - 16.0, 800.0 - 48.0 - theme::NAME_ROW - 8.0));
        assert_eq!(folded.0 - open.0, theme::FIELDS_WIDTH - theme::MINI_KEY, "folded, the key leaves the card's width to the picture");
        // Twin: the height never depends on the fold.
        assert_eq!(open.1, folded.1);
    }
}
