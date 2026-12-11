//! The export: the bar away, the photo or the selection on the card with the fields its files carry
//! beside it, and the export's column on the right, its sections down to Cancel and Export.

use crate::ds;
use crate::app::settings::{segments, switch};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Div, ObjectFit, SharedString, StyleRefinement, div, img, point, prelude::*};
use crate::ds::theme::px;
use oni_colour::Space;
use oni_export::presets::Preset;
use oni_export::settings::Format;
use oni_i18n::tr;

/// The caption's room under the picture, its gap included.
const CAPTION_ROOM: f32 = theme::LABEL_LINE + theme::SPACE_SM;

impl Studio {
    /// The card and the column, in the editor's place or the gallery's.
    pub fn export_mode(&self, cx: &Context<Self>) -> AnyElement {
        let card = crate::app::card::card().p(px(theme::SPACE_LG)).flex().items_center().gap(px(theme::SPACE_LG));
        let fields = match self.export.sheet.line.line.is_some() {
            true => self.line_card(cx).or_else(|| self.line_key(cx)),
            false => self.export_fields(),
        };
        // The card's top level with the picture's.
        let top = self.export_photo(cx).map_or(0.0, |(_, _, top)| top);
        let fields = fields.map(|f| div().h_full().flex_none().pt(px(top)).child(f));
        let card = card.children(fields).child(self.export_picture(cx));
        let left = div().flex_1().h_full().flex().flex_col().pl(px(theme::SPACE_SM)).pb(px(theme::SPACE_SM)).child(card);
        // The export's column travels in from the window's right edge as the bar leaves.
        let arriving = ((1.0 - self.travel()) * theme::PANEL_WIDTH).round();
        let column = div().relative().left(px(arriving)).w(px(theme::PANEL_WIDTH)).flex_none().h_full().child(self.export_panel(cx));
        div().flex_1().min_h_0().flex().child(left).child(column).into_any_element()
    }

    /// The artist and the copyright every file carries, on a card left of the picture.
    fn export_fields(&self) -> Option<Div> {
        let fields = self.export.sheet.fields.as_ref()?;
        let row = |title: &str, i: usize| div().flex().flex_col().gap(px(theme::SPACE_XS)).child(ds::caption(title.to_string())).child(fields[i].clone());
        let card = div().w(px(theme::FIELDS_WIDTH)).flex_none().p(px(theme::SPACE_SM)).flex().flex_col().gap(px(theme::SPACE_SM));
        Some(card.rounded(theme::radius_card()).bg(c(theme::PANEL)).child(row(tr("Artist"), 2)).child(row(tr("Copyright"), 3)))
    }

    /// The open photo as the canvas shows it, its box at its framed shape inside the room the last layout gave, its
    /// pixels under it; or the selection's tiles.
    fn export_picture(&self, cx: &Context<Self>) -> Div {
        let area = div().relative().flex_1().h_full().min_w_0().flex().flex_col().items_center().justify_center().gap(px(theme::SPACE_SM));
        let area = area.child(crate::ds::geom::probe("export-picture"));
        if self.editing {
            let kept = self.export_kept_size(cx);
            let photo = match self.export_photo(cx) {
                Some((w, h, _)) => div().w(px(w)).h(px(h)),
                None => div().w_full().flex_1().min_h_0(),
            };
            let photo = photo.child(self.canvas.clone().cached(StyleRefinement::default().size_full()));
            let folded = self.export.sheet.line.folded.then(|| self.export.sheet.line.fields.as_ref().map(|f| f[0].clone())).flatten();
            let name = folded.map(|f| div().w(px(theme::FIELDS_WIDTH)).child(self.named_field(f, cx)));
            let caption = kept.map(|(w, h)| ds::caption(format!("{w:.0} × {h:.0} px")));
            return area.child(photo).child(div().flex().items_center().gap(px(theme::SPACE_MD)).children(name).children(caption));
        }
        let tile = |t: std::sync::Arc<gpui::RenderImage>| div().size(px(theme::EXPORT_TILE)).child(img(t).size_full().object_fit(ObjectFit::Contain));
        let tiles = self.targets().into_iter().filter_map(|p| self.shown_tile(&p)).map(tile);
        area.child(div().id("export-tiles").max_h_full().overflow_y_scroll().flex().flex_wrap().justify_center().gap(px(theme::SPACE_MD)).children(tiles))
    }

    /// The open photo's box at its framed shape inside the room the last layout gave, and how far its top stands down.
    fn export_photo(&self, cx: &Context<Self>) -> Option<(f32, f32, f32)> {
        let (w, h) = self.export_kept_size(cx).filter(|(w, h)| *w > 0.0 && *h > 0.0)?;
        let room = crate::ds::geom::get("export-picture")?;
        let (rw, rh) = (f32::from(room.size.width), f32::from(room.size.height));
        let scale = (rw / w as f32).min((rh - CAPTION_ROOM) / h as f32);
        (scale > 0.0).then(|| ((w as f32 * scale).floor(), (h as f32 * scale).floor(), ((rh - h as f32 * scale - CAPTION_ROOM) / 2.0).max(0.0).round()))
    }

    /// The open photo's pixels once framed: the full frame a size typed caps.
    pub(crate) fn export_full(&self, cx: &Context<Self>) -> Option<(f64, f64)> {
        self.export_kept_size(cx)
    }

    /// The open photo's pixels once framed.
    fn export_kept_size(&self, cx: &Context<Self>) -> Option<(f64, f64)> {
        let full = self.canvas.read(cx).shown.as_ref().map(|s| s.full)?;
        Some(self.settings().geometry.kept_pixels(full))
    }

    /// The file's name under the title, or what a batch or a contact sheet asks next.
    fn export_subtitle(&self) -> String {
        let targets = self.targets();
        match targets.len() {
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
        let presets = ds::section("Presets").child(picker);
        let several = (!self.editing && self.selected.len() > 1).then(|| {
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
        let hdr = ds::section(oni_i18n::marked("HDR")).child(match jpeg {
            true => switch("hdr", tr("Brighter on HDR screens"), s.hdr, Studio::flip_hdr, cx),
            false => ds::switch::switch_as("hdr", tr("Brighter on HDR screens"), false, false).into_any_element(),
        });
        let pixels = self.export_kept_size(cx).map(|(w, h)| oni_settings::geometry::pixel_label(s.resize.output_size(w, h)));
        let pixels = (SharedString::from(tr("Pixels")), SharedString::from(pixels.unwrap_or_else(|| "—".into())));
        let bits = (SharedString::from(tr("Bit depth")), SharedString::from(oni_engine::export::bits(s.format())));
        let exif = ds::caption(tr("EXIF as set beside each photo; nothing of the scanner unless left there"));
        let count = self.targets().len();
        let weight = (!self.on_contact_sheet()).then(|| {
            let label = if count > 1 { tr("Estimated total size") } else { tr("Estimated size") };
            (SharedString::from(label), SharedString::from(oni_engine::export::weight(self.export.sheet.weight.weighed, count)))
        });
        let facts = ds::facts([pixels, bits].into_iter().chain(weight));
        let facts = div().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).child(facts).child(exif);
        let sections = several.into_iter().chain([presets, format, self.space_section(&s, cx), compression, size, hdr, facts]);
        let body = div().id("export-column").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().children(sections);
        let head = div().flex().flex_col().gap(px(theme::SPACE_XS)).p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        let head = head.child(ds::title(tr("Export"))).child(ds::note(self.export_subtitle(), false));
        let cancel = ds::cap("export-cancel", None, tr("Cancel"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.toggle_export_sheet(cx)));
        let go = ds::cap("export-go", None, tr("Export"), theme::ACCENT, true).on_click(cx.listener(|this, _e, window, cx| {
            this.toggle_export_sheet(cx);
            this.export(window, cx);
        }));
        let foot = div().flex().justify_between().p(px(theme::SPACE_MD)).child(cancel).child(go);
        div().size_full().flex().flex_col().bg(c(theme::PANEL)).child(head).child(body).child(foot)
    }

    /// The colour space, shared by the canvas and the export, and the profiles while Custom is picked.
    fn space_section(&self, s: &oni_export::Settings, cx: &Context<Self>) -> Div {
        let spaces = [tr("sRGB"), tr("P3"), tr("Adobe RGB"), tr("ProPhoto"), tr("Custom")].map(str::to_string);
        let custom = matches!(s.space(), Space::Profile(_)) || self.export.sheet.profiles.pending;
        let space = Space::BUILT_IN.iter().position(|x| x == s.space()).unwrap_or(if custom { Space::BUILT_IN.len() } else { usize::MAX });
        let section = ds::section(oni_i18n::marked("Colour space")).child(segments("space", &spaces, space, Studio::pick_space, cx));
        section.child(self.space_notes(s.space())).children(self.profile_section(cx))
    }
}
