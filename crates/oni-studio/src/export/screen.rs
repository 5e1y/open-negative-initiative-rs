//! The export: the bar away, the card opening from the editor's or the gallery's place to the window's whole room with a
//! line per photo, and the export's column travelling in on the right, its sections down to Cancel and Export.

use crate::ds;
use crate::app::settings::{segments, switch};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Div, SharedString, div, point, prelude::*};
use crate::ds::theme::px;
use oni_export::presets::Preset;
use oni_export::settings::Format;
use oni_i18n::tr;

/// The export's foot and its two keys laid unseen at their own widths, a gap apart, as the window laid them.
const FOOT: &str = "export-foot";
const FOOT_WHOLE: &str = "export-foot-whole";

/// Whether the foot, `room` wide, is too narrow for its keys apart on one line, `whole` wide; unmeasured, it is not.
pub fn stacked(room: Option<f32>, whole: Option<f32>) -> bool {
    matches!((room, whole), (Some(room), Some(whole)) if room < whole)
}

/// The words of the export's key: the photos it writes counted, or the contact sheet.
pub fn key_title(count: usize, sheet: bool) -> String {
    match count {
        _ if sheet => tr("EXPORT CONTACT SHEET").into(),
        n if n > 1 => oni_i18n::tr!("EXPORT {count} PHOTOS", count = n),
        _ => tr("EXPORT").into(),
    }
}

/// What the column warns of `count` sources of `of` holding 8 bits a channel: none, all of them, or how many.
pub fn low_precision(count: usize, of: usize) -> String {
    match count {
        0 => String::new(),
        n if n == of => tr("8-bit source: shadows may band once inverted").into(),
        n => oni_i18n::tr!("{count} of {of} sources are 8-bit: their shadows may band once inverted", count = n, of = of),
    }
}

/// The card's place in a room `w` by `h` at `t` of its travel, and its rest: it opens from where the editor's or the
/// gallery's card stood between its columns shown, over its status line, to its rest inset in the room.
pub fn card_place((w, h): (f32, f32), (library, panel): (bool, bool), t: f32) -> ([f32; 4], [f32; 4]) {
    let rest = [theme::SPACE_SM, 0.0, w - theme::SPACE_SM, h - theme::SPACE_SM];
    let left = if library { theme::LIBRARY_WIDTH } else { 0.0 };
    let right = if panel { w } else { w + theme::PANEL_WIDTH };
    let beside = [left, 0.0, right - left, h - theme::STATUS_HEIGHT - 2.0 * theme::SPACE_SM];
    (std::array::from_fn(|i| (beside[i] + (rest[i] - beside[i]) * t).round()), rest)
}

impl Studio {
    /// The card and the column, in the editor's place or the gallery's.
    pub fn export_mode(&self, cx: &Context<Self>) -> AnyElement {
        let room = div().relative().flex_1().h_full().child(ds::geom::anchor("export-room")).children(self.export_card(cx));
        let room = room.children(self.export_flight_view());
        // The export's column travels in from the window's right edge as the bar leaves.
        let arriving = ((1.0 - self.travel()) * theme::PANEL_WIDTH).round();
        let panel = div().relative().left(px(arriving)).size_full().child(self.export_panel(cx));
        let column = div().w(px(theme::PANEL_WIDTH)).flex_none().h_full().overflow_hidden().child(panel);
        div().flex_1().min_h_0().flex().child(room).child(column).into_any_element()
    }

    /// The card's place in the room at the export's travel, and its rest.
    pub(crate) fn export_card_place(&self) -> Option<([f32; 4], [f32; 4])> {
        let b = ds::geom::get("export-room")?;
        let gallery = !self.editing;
        let beside = (gallery || !self.editor.library_hidden, gallery || !self.editor.panel.hidden);
        Some(card_place((f32::from(b.size.width).round(), f32::from(b.size.height).round()), beside, self.travel()))
    }

    /// The card at its place, its lines laid at their rest whatever its size on the way.
    fn export_card(&self, cx: &Context<Self>) -> Option<Div> {
        let ([x, y, w, h], rest) = self.export_card_place()?;
        let lines = div().absolute().left(px(rest[0] - x)).top(px(rest[1] - y)).w(px(rest[2])).h(px(rest[3])).child(self.export_column(cx));
        Some(div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)).flex().child(crate::app::card::card().child(lines)))
    }

    /// The pixels a size typed caps: a contact sheet's whole, else the first photo's once framed, the open photo's as the
    /// canvas holds it, another's as its line reads it.
    pub(crate) fn export_full(&self, cx: &Context<Self>) -> Option<(f64, f64)> {
        let open = self.editing && self.export_targets().first().is_some_and(|p| p == self.path());
        match self.on_contact_sheet() {
            true => self.sheet_drawn().map(|(size, _)| size),
            false => open.then(|| self.kept_size(cx)).flatten().or_else(|| self.first_size()),
        }
    }

    /// The file's name under the title, or what a batch or a contact sheet asks next; while an export runs, that this one
    /// waits for it. A contact sheet under way counts no photo and writes one file.
    pub(crate) fn export_subtitle(&self) -> String {
        let targets = self.export_targets();
        let (done, total) = match self.export.written {
            (_, 0) => (0, 1),
            written => written,
        };
        match targets.len() {
            _ if self.export.running.is_some() => {
                oni_i18n::tr!("An export is under way, {done} of {total}: this one can start once it ends.", done = done, total = total)
            }
            _ if self.export.stopped.is_some() => {
                let n = self.export.stopped.unwrap_or_default() as u64;
                oni_i18n::trn("Stopped after {n} file was written.", "Stopped after {n} files were written.", n)
            }
            n if n > 1 && self.on_contact_sheet() => oni_i18n::tr!("{count} photos on one contact sheet. You will be asked for its name.", count = n),
            n if n > 1 => oni_i18n::tr!("{count} photos. You will be asked for a folder; each file takes the name under its preview.", count = n),
            _ => targets.first().and_then(|p| std::path::Path::new(p).file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }

    /// The column: its title, its sections, then Cancel and Export.
    fn export_panel(&self, cx: &Context<Self>) -> Div {
        let s = self.export_kept();
        let kept = self.kept_presets();
        let lit = Studio::lit_preset(&kept, &s);
        let named = lit.map_or_else(|| tr("No preset").to_string(), |i| Preset::ALL.get(i).map_or_else(|| kept[i - Preset::ALL.len()].name.clone(), |p| tr(p.raw_value()).into()));
        let picker = ds::pill("export-preset", named).h(px(theme::WELL)).on_click(cx.listener(|this, _e, _w, cx| {
            let at = crate::ds::geom::get("export-preset").map_or(point(px(0.0), px(0.0)), |b| point(b.origin.x, b.origin.y + b.size.height));
            this.preset_menu(at, cx);
        }));
        let presets = ds::section(oni_i18n::marked("Presets")).child(picker);
        let several = (self.export_targets().len() > 1).then(|| {
            let ways = [tr("Separate Photos"), tr("Contact Sheet")].map(str::to_string);
            ds::section(oni_i18n::marked("Export as")).child(segments("as", &ways, usize::from(self.export.sheet.contact), Studio::pick_as, cx))
        });
        let format = Format::ALL.iter().position(|f| *f == s.format()).unwrap_or(0);
        let formats = Format::ALL.map(|f| tr(f.raw_value()).to_string());
        let format = ds::section(oni_i18n::marked("Format")).child(segments("format", &formats, format, Studio::pick_format, cx));
        let jpeg = s.format() == Format::Jpeg;
        let compression = ds::section(oni_i18n::marked("Compression")).child(match jpeg {
            true => self.quality_row(cx),
            false => switch("zip", tr("ZIP, lossless"), s.compress_tiff, Studio::flip_zip, cx),
        });
        let size = ds::section(oni_i18n::marked("Size")).child(self.size_row(s.resize, cx));
        // A TIFF keeps the choice made for the JPEG, shown out of reach.
        let hdr = ds::section(oni_i18n::marked("HDR")).child(match jpeg {
            true => switch("hdr", tr("Brighter on HDR screens"), s.hdr, Studio::flip_hdr, cx),
            false => ds::switch::switch_as("hdr", tr("Brighter on HDR screens"), s.hdr, false).into_any_element(),
        });
        let pixels = self.export_full(cx).map(|(w, h)| oni_settings::geometry::pixel_label(s.resize.output_size(w, h)));
        let pixels = (SharedString::from(tr("Pixels")), SharedString::from(pixels.unwrap_or_else(|| "—".into())));
        let bits = (SharedString::from(tr("Bit depth")), SharedString::from(oni_engine::export::bits(s.format())));
        let exif = ds::note(tr("EXIF as set beside each photo; nothing of the scanner unless left there"), false);
        let count = self.export_targets().len();
        // A contact sheet is one file.
        let files = if self.on_contact_sheet() { 1 } else { count };
        let label = if files > 1 { tr("Estimated total size") } else { tr("Estimated size") };
        let weight = (SharedString::from(label), SharedString::from(oni_engine::export::weight(self.export.sheet.weight.weighed, files)));
        let facts = ds::facts([pixels, bits, weight]);
        let low = low_precision(self.export.sheet.line.low, self.export.sheet.line.paths.len());
        let low = (!low.is_empty()).then(|| ds::note(low, true));
        let facts = div().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).child(facts).children(low).child(exif);
        let sections = several.into_iter().chain([presets, format, self.space_section(&s, cx), compression, size, hdr, facts]);
        let body = ds::scroller::scrolled_on("export-column", div().flex().flex_col().children(sections)).flex_1().min_h_0();
        let head = div().flex().flex_col().gap(px(theme::SPACE_XS)).p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        let head = head.child(ds::title(tr("Export"))).child(ds::note(self.export_subtitle(), false));
        let foot = div().p(px(theme::SPACE_MD)).child(self.export_foot(count, cx));
        div().size_full().flex().flex_col().bg(c(theme::PANEL)).child(head).child(body).child(foot)
    }

    /// Cancel at the left, the commit at the right; too narrow for both apart on one line, the commit takes a line of its
    /// own under Cancel, across the column, as a row of the two laid unseen measures.
    fn export_foot(&self, count: usize, cx: &Context<Self>) -> Div {
        // Cancel leaves the sheet, an export under way going on; Return writes nothing, the key alone does.
        let cancel = ds::cap("export-cancel", None, tr("Cancel"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.leave_export(cx)));
        let exporting = self.export.running.is_some();
        let title = if exporting { tr("Exporting…").to_string() } else { key_title(count, self.on_contact_sheet()) };
        // Its file or folder asked, the key waits for the answer.
        let ready = count > 0 && !exporting && !self.export.asking;
        let go = ds::cap("export-go", None, &title, theme::ACCENT, ready).when(ready, |k| k.on_click(cx.listener(|this, _e, _w, cx| this.export(cx))));
        let ruler = div().absolute().invisible().flex().gap(px(theme::SPACE_MD)).child(ds::geom::anchor(FOOT_WHOLE));
        let ruler = ruler.child(ds::cap("export-cancel-ruler", None, tr("Cancel"), theme::KEYCAP, false)).child(ds::cap("export-go-ruler", None, &title, theme::ACCENT, false));
        let foot = div().relative().flex().flex_col().gap(px(theme::SPACE_SM)).child(ds::geom::anchor(FOOT)).child(ruler);
        match stacked(ds::geom::get(FOOT).map(|b| f32::from(b.size.width)), ds::geom::get(FOOT_WHOLE).map(|b| f32::from(b.size.width))) {
            true => foot.child(div().flex().child(cancel)).child(go.w_full()),
            false => foot.child(div().flex().justify_between().gap(px(theme::SPACE_MD)).child(cancel).child(go)),
        }
    }

    /// The colour space, shared by the canvas and the export, and the profiles while Custom is picked.
    fn space_section(&self, s: &oni_export::Settings, cx: &Context<Self>) -> Div {
        let spaces = [tr("sRGB"), tr("P3"), tr("Adobe RGB"), tr("ProPhoto"), tr("Custom")].map(str::to_string);
        let space = crate::export::profiles::space_lit(s.space(), self.export.sheet.profiles.pending);
        let section = ds::section(oni_i18n::marked("Colour space")).child(segments("space", &spaces, space, Studio::pick_space, cx));
        section.child(self.space_notes(s.space())).children(self.profile_section(false, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_names_what_the_export_writes() {
        assert_eq!(key_title(1, false), "EXPORT");
        assert_eq!(key_title(3, false), "EXPORT 3 PHOTOS");
        assert_eq!(key_title(3, true), "EXPORT CONTACT SHEET", "a contact sheet is one file whatever its photos");
        // Twin: one photo never reads as a count.
        assert_ne!(key_title(1, false), "EXPORT 1 PHOTOS");
    }

    #[test]
    fn the_warning_counts_the_8_bit_sources() {
        assert_eq!(low_precision(0, 3), "", "no 8-bit source, no warning");
        assert_eq!(low_precision(1, 1), "8-bit source: shadows may band once inverted");
        assert_eq!(low_precision(1, 3), "1 of 3 sources are 8-bit: their shadows may band once inverted");
        // Twin: every source 8-bit reads as the lone warning, never as a count.
        assert_ne!(low_precision(3, 3), "3 of 3 sources are 8-bit: their shadows may band once inverted");
    }

    #[test]
    fn the_commit_takes_its_own_line_once_the_foot_is_too_narrow_for_both_keys() {
        assert!(stacked(Some(308.0), Some(316.0)), "a foot narrower than its keys apart stacks them");
        assert!(!stacked(Some(308.0), Some(300.0)), "twin: one wide enough keeps them on one line");
        assert!(!stacked(None, Some(316.0)) && !stacked(Some(308.0), None), "unmeasured, the foot lays one line");
    }

    #[test]
    fn a_contact_sheets_size_note_speaks_of_the_whole_sheet() {
        use crate::help::notes::{Shown, note_in};
        let sheet = note_in("Size", Shown { cmy: false, sheet: true }).unwrap();
        assert!(sheet.starts_with("The whole sheet's pixels"), "{sheet}");
        let photo = note_in("Size", Shown::default()).unwrap();
        assert!(photo.starts_with("The first photo's pixels"), "twin: separate photos keep the first photo's note: {photo}");
    }

    #[test]
    fn the_card_opens_from_beside_the_columns_to_its_rest() {
        let room = (1000.0, 700.0);
        let (start, rest) = card_place(room, (true, true), 0.0);
        let low = 700.0 - theme::STATUS_HEIGHT - 2.0 * theme::SPACE_SM;
        assert_eq!(start, [theme::LIBRARY_WIDTH, 0.0, 1000.0 - theme::LIBRARY_WIDTH, low], "it starts where the card stood");
        assert_eq!(card_place(room, (true, true), 1.0).0, rest, "it ends at its rest");
        assert_eq!(rest, [theme::SPACE_SM, 0.0, 1000.0 - theme::SPACE_SM, 700.0 - theme::SPACE_SM]);
        let half = card_place(room, (true, true), 0.5).0;
        assert_eq!(half[0], ((theme::LIBRARY_WIDTH + theme::SPACE_SM) / 2.0).round(), "halfway, halfway across: {half:?}");
        // A hidden panel had the card run under the export's column: it narrows as it opens.
        assert_eq!(card_place(room, (false, false), 0.0).0[2], 1000.0 + theme::PANEL_WIDTH);
        // Twin: the card laid at its rest from the start would never travel.
        assert_ne!(start, rest);
    }
}
