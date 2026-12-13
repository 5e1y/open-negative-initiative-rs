//! The centre's card, the gallery's grid or the editor's photo on the canvas's grey, and the status line under it: the
//! medals that rate what it shows, then what it says of it, or the load under way. The editor's card carries its band of keys.

use crate::ds::{self, Told, mini};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{Context, Div, ParentElement, SharedString, Styled, div, prelude::*};
use crate::ds::theme::px;
use oni_i18n::{tr, trn};
use oni_settings::Medal;

const PODIUM: [Medal; 3] = [Medal::Gold, Medal::Silver, Medal::Bronze];

/// The card's ground: the canvas's grey, rounded on the column's ground.
pub fn card() -> Div {
    let card = div().relative().flex_1().min_h_0().bg(c(theme::CANVAS)).rounded(theme::radius_card()).overflow_hidden();
    card.child(ds::geom::anchor("card"))
}

/// What a space is for, in a few words beside its name; a profile's own name already says it.
fn hint(space: &oni_colour::Space) -> &'static str {
    let hints = [tr("web & social"), tr("phones & screens"), tr("print"), tr("wide print"), tr("paper")];
    hints[oni_colour::Space::BUILT_IN.iter().position(|s| s == space).unwrap_or(4)]
}

/// Small words of the status line.
fn small(words: impl Into<SharedString>, ink: theme::Colour) -> Div {
    div().text_size(px(theme::CAPTION_SIZE)).text_color(c(ink)).whitespace_nowrap().child(words.into())
}

impl Studio {
    /// The gallery's heading: the ONI Trash, the project shown, or the folder of the photo at hand.
    pub fn gallery_title(&self) -> String {
        if self.gallery.trash_open {
            return tr("ONI Trash").to_string();
        }
        if let Some(p) = self.projects.showing.and_then(|id| self.projects.file.projects.iter().find(|p| p.id == id)) {
            return p.name.clone();
        }
        let folder = self.paths.get(self.index).and_then(|p| std::path::Path::new(p).parent().map(|f| f.to_string_lossy().into_owned()));
        folder.map(|f| oni_library::paths::name(&f)).unwrap_or_default()
    }

    /// The status line: Rating's medals, outside the ONI Trash, then what loads with its count and progress, or what the
    /// card shows, the seal of an RGB frame it names alone and the hint at its far end.
    pub fn status_line(&self, cx: &Context<Self>) -> Div {
        let line = div().h(px(theme::STATUS_HEIGHT + 2.0 * theme::SPACE_SM)).flex_none().flex().items_center().pl(px(theme::SPACE_LG)).pr(px(theme::SPACE_LG));
        // A roll's Prepare says what its measure does, with no medal or hint beside it.
        let preparing = self.prepare_status();
        let rated = !self.reach().is_empty() && (self.editing || !self.gallery.trash_open) && preparing.is_none();
        let line = line.gap(px(theme::SPACE_LG)).overflow_hidden().when(rated, |d| d.child(self.medal_keys(cx)));
        // Its words stand for any load under way, as its own writing does.
        if let Some(said) = preparing {
            return line.child(small(said, theme::TEXT_SECONDARY));
        }
        if let Some(busy) = self.busy_line(cx) {
            return line.child(busy);
        }
        let alone = named_alone(self.editing, self.together(), self.gallery.trash_open, &self.selected, self.index);
        let seal = alone.and_then(|i| self.paths.get(i)).filter(|p| leads(self.gallery.seals.get(*p)));
        let seal = seal.map(|_| div().relative().flex_none().child(ds::marks::seal(tr("RGB"), ds::marks::Metal::Holographic)).child(ds::geom::probe("status-seal")));
        let words = div().flex().items_center().gap(px(theme::SPACE_SM)).min_w_0().child(small(self.status_said(cx), theme::TEXT_SECONDARY)).children(seal);
        let hint = self.status_hint().map(|h| div().ml_auto().flex_none().child(small(h, theme::TEXT_TERTIARY)));
        line.child(words).children(hint)
    }

    /// Once a roll prepared opens on one frame alone, how to show every frame together; in the gallery, while the
    /// development pauses, that it does.
    pub fn status_hint(&self) -> Option<String> {
        if !self.editing {
            let paused = oni_engine::welcome::paused(oni_library::wrapped::day());
            return paused.then(|| tr("Development and new features are paused from Dec 15 to Jan 15.").into());
        }
        let alone = self.editing && !self.together() && self.prepare.landed.as_deref() == Some(self.path());
        let chord = format!("{}A", oni_engine::platform::keys(oni_engine::platform::Platform::THIS).command);
        alone.then(|| tr("Select All ({}) to edit the whole roll").replacen("{}", &chord, 1))
    }

    /// The open photo's name, place and size; in the gallery the photos shown, the one selected or the count selected.
    pub(crate) fn status_words(&self, cx: &Context<Self>) -> String {
        self.status_of(&self.listing(), cx)
    }

    /// `status_words` on the listing `listing`.
    pub(crate) fn status_of(&self, listing: &crate::gallery::listing::Listing, cx: &Context<Self>) -> String {
        if let Some(words) = self.together_words().filter(|_| self.editing) {
            return words;
        }
        if self.editing {
            let stem = std::path::Path::new(self.path()).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let (number, count) = listing.place(self.index, self.paths.len());
            let mut words = format!("{stem} · {}", oni_i18n::tr!("Frame {number} of {count}", number = number, count = count));
            if let Some((w, h)) = self.canvas.read(cx).shown.as_ref().map(|s| s.full) {
                words += &format!(" · {w:.0} × {h:.0}");
            }
            if self.store.kept() {
                words = format!("{words} · {}", tr("Settings saved"));
            }
            return words;
        }
        let shown = &listing.shown;
        let one = self.selected.first().and_then(|&i| self.paths.get(i)).filter(|_| self.selected.len() == 1 && !self.gallery.trash_open);
        let words = match (self.selected.len(), one) {
            (0, _) if self.gallery.trash_open => oni_i18n::tr!("{photos} in the ONI Trash", photos = trn("{n} photo", "{n} photos", shown.len() as u64)),
            (0, _) => trn("{n} photo", "{n} photos", shown.len() as u64),
            // One photo picked is named, as the editor names the open one.
            (_, Some(path)) => oni_library::paths::name(path),
            (n, None) => trn("{n} selected", "{n} selected", n as u64),
        };
        let away = shown.iter().filter(|&&i| self.paths.get(i).is_some_and(|p| self.gallery.away.contains_key(p))).count();
        match away {
            0 => words,
            _ if self.gallery.trash_open => words,
            n => format!("{words} · {}", trn("{n} original missing", "{n} originals missing", n as u64)),
        }
    }

    /// Rating: three medals that rate the open photo or the selection, the one it wears lit; one photo's own takes it off.
    /// Each is on Tab's walk, Return or Space laying it, as a tile's are not, the grid keeping the keyboard there.
    fn medal_keys(&self, cx: &Context<Self>) -> Div {
        let targets = self.reach();
        let worn: Vec<Medal> = targets.iter().map(|p| self.gallery.medals.get(p).copied().unwrap_or_default()).collect();
        let current = worn.first().copied().filter(|m| worn.iter().all(|w| w == m));
        let alone = targets.len() == 1;
        let sides = (theme::MINI_KEY, theme::MINI_KEY - 2.0 * theme::SPACE_XXS);
        let keys = PODIUM.into_iter().enumerate().map(|(i, medal)| {
            let lit = current == Some(medal);
            let tip = crate::gallery::medals::medal_tip(medal, alone && lit);
            let landing = targets.first().and_then(|p| self.key_landing(p, i + 1)).filter(|_| lit);
            let id = SharedString::from(format!("medal-{}", i + 1));
            let key = crate::gallery::medals::medal_key(id.clone(), i + 1, sides, lit, landing, tip);
            let key = crate::ds::keycap::focus::tabbed(key, &id, px(theme::MINI_KEY / 2.0), false, true);
            key.on_click(cx.listener(move |this, _e, _w, cx| {
                let off = this.reach().len() == 1 && lit;
                this.lay_medal(if off { Medal::None } else { medal }, cx);
            }))
        });
        div().flex().items_center().gap(px(theme::SPACE_XS)).flex_none().child(small(tr("Rating"), theme::TEXT_SECONDARY)).children(keys)
    }

    /// The band over the photo: the library's toggle at its left, the zoom and the panel's toggle at its right.
    pub fn canvas_band(&self, cx: &Context<Self>) -> Div {
        // A folded column leaves its key where it stood, so the hand finds it again where it pressed it.
        let room = |folded: bool, width: f32| px(if folded { width } else { 0.0 });
        let band = div().absolute().top_0().left(room(self.editor.library_hidden, theme::LIBRARY_WIDTH)).right(room(self.editor.panel.hidden, theme::PANEL_WIDTH));
        let band = band.h(px(theme::CARD_PAD)).px(px(theme::SPACE_SM)).flex().items_center();
        let keys = oni_engine::platform::keys(oni_engine::platform::Platform::THIS);
        let told = |words: &str, chord: String| words.replacen("{}", &chord, 1);
        let library_tip = if self.editor.library_hidden { tr("Show the Library ({})") } else { tr("Hide the Library ({})") };
        let panel_tip = if self.editor.panel.hidden { tr("Show the Panel ({})") } else { tr("Hide the Panel ({})") };
        // Over the photo's ground a mini key keeps the keycap's face, which the flat one's light grey would lose.
        let mini = |id: &'static str, glyph: &'static str, enabled: bool| mini(id, Some(glyph), None, enabled).bg(c(theme::KEYCAP));
        let library = mini("library-toggle", "menu-left", true).told(told(library_tip, format!("{}[", keys.option_command))).on_click(cx.listener(|this, _e, _w, cx| {
            this.editor.library_hidden = !this.editor.library_hidden;
            cx.notify();
        }));
        // A zoom past the preview's own pixels says so: its grain and sharpness are not the file's.
        let (enlarged, can_out, can_in) = self.zoom_reach(cx);
        let zoom = self.zoom_shown(cx).unwrap_or_default();
        let zoom = if enlarged { oni_i18n::tr!("{zoom} · preview", zoom = zoom) } else { zoom };
        let zoom = div().id("zoom-readout").child(small(zoom, theme::TEXT));
        let zoom = zoom.when(enlarged, |d| d.told(tr("Enlarged from its preview: the grain and sharpness are not the file’s own")));
        let out = mini("zoom-out", "minus", can_out).told(told(tr("Zoom Out ({})"), format!("{}−", keys.command)));
        let out = out.when(can_out, |d| d.on_click(cx.listener(|this, _e, _w, cx| this.zoom_step(-1, cx))));
        let into = mini("zoom-in", "plus", can_in).told(told(tr("Zoom In ({})"), format!("{}+", keys.command)));
        let into = into.when(can_in, |d| d.on_click(cx.listener(|this, _e, _w, cx| this.zoom_step(1, cx))));
        let panel = mini("panel-toggle", "menu-right", true).told(told(panel_tip, format!("{}]", keys.option_command))).on_click(cx.listener(|this, _e, _w, cx| {
            this.editor.panel.hidden = !this.editor.panel.hidden;
            cx.notify();
        }));
        let right = div().relative().flex().items_center().gap(px(theme::SPACE_SM)).child(zoom).child(out).child(into).child(ds::geom::probe(ZOOM));
        let chip = self.renderer.proof.lock().ok().map(|p| p.space.clone()).map(|space| {
            let open = self.export.sheet.chooser.is_some();
            let chip = ds::menu::chip(crate::export::profiles::CHIP, space.title(), hint(&space), open, true);
            let laid = |name: &str| ds::geom::get(name).map(|b| (f32::from(b.left()), f32::from(b.right())));
            let room = chip_room(laid(BAND), laid("library-toggle"), laid(ZOOM));
            let chip = chip.when_some(room, |d, room| d.max_w(px(room)));
            let chip = chip.told(tr("Colour space, shared by the canvas and the export"));
            let chip = chip.on_click(cx.listener(|this, _e, window, cx| this.toggle_space_chip(window, cx)));
            div().absolute().inset_0().flex().items_center().justify_center().child(chip)
        });
        let band = band.children(chip).children(self.space_chooser(cx)).child(library).child(div().flex_1()).child(right);
        band.child(div().w(px(theme::SPACE_MD))).child(panel).child(ds::geom::probe(BAND))
    }
}

/// The photo the status line names alone: the open one, its frames not together; in a folder's gallery the one selected.
fn named_alone(editing: bool, together: bool, trash_open: bool, selected: &std::collections::BTreeSet<usize>, index: usize) -> Option<usize> {
    match editing {
        true => (!together).then_some(index),
        false => selected.first().copied().filter(|_| selected.len() == 1 && !trash_open),
    }
}

/// Whether a tile's seal marks a frame leading its RGB passes, every pass there or one gone.
fn leads(seal: Option<&crate::gallery::reading::Seal>) -> bool {
    matches!(seal, Some(crate::gallery::reading::Seal::Rgb | crate::gallery::reading::Seal::Gone(..)))
}

/// The canvas's band and its zoom keys, as the colour-space chip reads where they were laid.
const BAND: &str = "canvas-band";
const ZOOM: &str = "canvas-zoom";

/// The colour-space chip's widest, centred on the band between the library's key and the zoom's readout, a gap off each,
/// narrowed alike on both sides where one leaves less room; none until all three were laid.
fn chip_room(band: Option<(f32, f32)>, library: Option<(f32, f32)>, zoom: Option<(f32, f32)>) -> Option<f32> {
    let (((left, right), (_, start)), (end, _)) = band.zip(library).zip(zoom)?;
    let middle = (left + right) / 2.0;
    let half = (middle - start - theme::SPACE_SM).min(end - theme::SPACE_SM - middle);
    Some((2.0 * half).max(0.0).floor())
}

#[cfg(test)]
mod tests {
    use super::{chip_room, leads, named_alone};
    use crate::gallery::reading::Seal;
    use std::collections::BTreeSet;

    #[test]
    fn the_status_line_seals_the_one_frame_it_names_when_it_leads_passes() {
        let one = BTreeSet::from([4]);
        assert_eq!(named_alone(false, false, false, &one, 2), Some(4), "the gallery names the photo selected alone");
        assert_eq!(named_alone(true, false, false, &BTreeSet::new(), 2), Some(2), "the editor its open photo");
        // Twins: several selected, the ONI Trash's pick and frames together are named by none.
        assert_eq!(named_alone(false, false, false, &BTreeSet::from([1, 4]), 2), None);
        assert_eq!(named_alone(false, false, true, &one, 2), None);
        assert_eq!(named_alone(true, true, false, &one, 2), None);
        assert!(leads(Some(&Seal::Rgb)) && leads(Some(&Seal::Gone(0, "R.tif".into()))));
        assert!(!leads(Some(&Seal::Unsupported("AVIF".into()))) && !leads(None), "twin: a format's seal is no lead's");
    }

    #[test]
    fn the_chip_narrows_alike_on_both_sides_to_the_nearer_key() {
        // A band 0 to 600, its library key ending at 40 and the zoom starting at 420: the zoom is nearer the middle.
        assert_eq!(chip_room(Some((0.0, 600.0)), Some((8.0, 40.0)), Some((420.0, 560.0))), Some(224.0));
        // Twin: the zoom further out, the library key is the nearer and gives the room.
        assert_eq!(chip_room(Some((0.0, 600.0)), Some((8.0, 40.0)), Some((580.0, 590.0))), Some(504.0));
        assert_eq!(chip_room(Some((0.0, 100.0)), Some((8.0, 60.0)), Some((70.0, 90.0))), Some(0.0), "no room is none, never less");
        assert_eq!(chip_room(None, Some((8.0, 40.0)), Some((420.0, 560.0))), None, "the band not laid yet caps nothing");
    }
}
