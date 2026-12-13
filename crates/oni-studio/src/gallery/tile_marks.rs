//! A tile's marks over its picture: its medal or, under the hand where they fit, its medal keys; an RGB frame's seal, a
//! format no reader takes or its JPEG's tag; an original out of reach faded under its state's disc; what holds the photo
//! back said under the hand anywhere on the tile.

use crate::ds::marks::{self, Metal};
use crate::ds::Told;
use crate::gallery::medals::TILE_KEY;
use crate::gallery::reading::Seal;
use crate::studio::Studio;
use crate::ds::theme::{self, px};
use gpui::{AnyElement, Context, Img, InteractiveElement, IntoElement, ObjectFit, ParentElement, RenderImage, SharedString, Styled, StyledImage, div, img};
use std::sync::Arc;
use oni_i18n::tr;
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::presence::{Away, Presence};

/// Whether a tile `w` by `h` holds its medal keys inside its picture over less than half its height, so a press beside
/// them still reaches the photo.
pub fn keys_fit(w: f32, h: f32) -> bool {
    3.0 * TILE_KEY + 2.0 * marks::INSET <= w && 2.0 * TILE_KEY <= h
}

/// Whether a tile's medal keys stand in for its medal under the hand: outside the ONI Trash, its original at hand and
/// room for them; elsewhere its medal stays.
pub fn keyed(trash_open: bool, away: bool, (w, h): (f32, f32)) -> bool {
    !trash_open && !away && keys_fit(w, h)
}

/// An RGB frame's seal in words and foil: RGB, or the pass gone and where it was.
pub fn seal_words(seal: &Seal) -> (String, Metal, Option<String>) {
    match seal {
        Seal::Rgb => (tr("RGB").to_string(), Metal::Holographic, None),
        Seal::Gone(0, pass) => (tr("R missing").to_string(), Metal::Red, Some(oni_i18n::tr!("Its red pass “{pass}” is missing beside it.", pass = pass))),
        Seal::Gone(1, pass) => (tr("G missing").to_string(), Metal::Red, Some(oni_i18n::tr!("Its green pass “{pass}” is missing beside it.", pass = pass))),
        Seal::Gone(_, pass) => (tr("B missing").to_string(), Metal::Red, Some(oni_i18n::tr!("Its blue pass “{pass}” is missing beside it.", pass = pass))),
        Seal::Unsupported(format) => (format.clone(), Metal::Red, Some(oni_i18n::tr!("Format not supported ({format})", format = format))),
    }
}

/// Where an original out of reach was, and why it cannot be reached; its state's glyph.
pub fn away_words(presence: Presence, path: &str, computer: &Computer) -> (String, &'static str) {
    let disk = computer.volume_root(path).map(|r| paths::name(&r)).filter(|n| !n.is_empty());
    match presence {
        Presence::Offline(Away::Disconnected) => match disk {
            Some(disk) => (oni_i18n::tr!("Original on “{disk}”, which is not connected: {path}", disk = disk, path = oni_i18n::named(path)), "offline"),
            None => (oni_i18n::tr!("Original on a disk not connected: {path}", path = oni_i18n::named(path)), "offline"),
        },
        Presence::Offline(Away::Denied) => (oni_i18n::tr!("ONI is refused access to the original at {path}", path = oni_i18n::named(path)), "warning"),
        Presence::Missing | Presence::Present => (oni_i18n::tr!("Original not found at {path}", path = oni_i18n::named(path)), "question"),
    }
}

impl Studio {
    /// Photo `path`'s picture on its tile, greyed and faded while its original is out of reach.
    pub(crate) fn tile_picture(&self, picture: Arc<RenderImage>, path: &str) -> Img {
        let away = self.gallery.away.contains_key(path);
        // An image paints its own corners: the cell's rounding clips nothing.
        let shown = img(picture).size_full().rounded(theme::radius_card()).object_fit(ObjectFit::Contain);
        shown.grayscale(away).opacity(if away { marks::FADED } else { 1.0 })
    }

    /// What holds photo `path` back, said under the hand anywhere on its tile `id`, and its original's state's disc in
    /// the corner while it is out of reach: where it was, that the cloud keeps it, its format or which of its passes is gone.
    pub(crate) fn tile_absence(&self, id: &str, path: &str) -> (Option<AnyElement>, Option<AnyElement>) {
        let presence = self.gallery.away.get(path).map(|&p| away_words(p, path, &self.gallery.computer));
        let seal = || self.gallery.seals.get(path).and_then(|s| seal_words(s).2);
        let cloud = || self.gallery.cloud.contains(path).then(|| tr("In the cloud: opening it downloads it").to_string());
        let note = presence.as_ref().map(|(note, _)| note.clone()).or_else(cloud).or_else(seal);
        let note = note.map(|note| div().id(SharedString::from(format!("{id}-note"))).absolute().inset_0().told(note).into_any_element());
        let disc = presence.map(|(_, glyph)| {
            let disc = div().id(SharedString::from(format!("{id}-away"))).child(marks::disc(glyph));
            div().absolute().right(px(marks::INSET)).top(px(marks::INSET)).child(disc).into_any_element()
        });
        (note, disc)
    }

    /// Photo `i`'s marks on its `w` by `h` tile, `group` its hover's: medal or keys, seal or tag, an absence's disc.
    pub(crate) fn tile_marks(&self, i: usize, (w, h): (f32, f32), group: SharedString, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(path) = self.paths.get(i) else { return Vec::new() };
        // The note lies under the marks, the disc over them.
        let (note, disc) = self.tile_absence(&format!("tile-{i}"), path);
        let mut out: Vec<AnyElement> = note.into_iter().collect();
        let keys = keyed(self.gallery.trash_open, self.gallery.away.contains_key(path), (w, h));
        if let Some(badge) = self.tile_badge(path, keys.then(|| group.clone())) {
            out.push(badge.into_any_element());
        }
        if keys {
            out.push(self.tile_keys(i, group.clone(), cx).into_any_element());
        }
        let corner = |d: gpui::Div| d.absolute().right(px(marks::INSET)).bottom(px(marks::INSET));
        if let Some((words, metal, _)) = self.gallery.seals.get(path).map(seal_words) {
            out.push(corner(div()).child(marks::seal(words, metal)).into_any_element());
        } else if let Some(tag) = self.gallery.companions.get(path) {
            out.push(corner(div()).child(marks::tag(tag.clone())).into_any_element());
        }
        out.extend(disc);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_medal_keys_show_only_where_they_leave_room_for_the_photo() {
        let least = 3.0 * TILE_KEY + 2.0 * marks::INSET;
        assert!(keys_fit(least, 2.0 * TILE_KEY));
        // Twins: a hair narrower or shorter and the keys stay away.
        assert!(!keys_fit(least - 1.0, 2.0 * TILE_KEY));
        assert!(!keys_fit(least, 2.0 * TILE_KEY - 1.0));
    }

    #[test]
    fn a_tile_s_medal_gives_way_under_the_hand_only_where_its_keys_stand_in() {
        let room = (3.0 * TILE_KEY + 2.0 * marks::INSET, 2.0 * TILE_KEY);
        assert!(keyed(false, false, room), "a folder's tile with room shows its keys in place of its medal");
        // Twins: the ONI Trash, an original out of reach and a tile too small keep the medal under the hand.
        assert!(!keyed(true, false, room));
        assert!(!keyed(false, true, room));
        assert!(!keyed(false, false, (room.0 - 1.0, room.1)));
    }

    #[test]
    fn a_pass_gone_says_which_in_red_foil_and_a_whole_triplet_reads_rgb() {
        assert_eq!(seal_words(&Seal::Rgb).1, Metal::Holographic);
        let (words, metal, note) = seal_words(&Seal::Gone(1, "B.tif".into()));
        assert_eq!((words.as_str(), metal), ("G missing", Metal::Red));
        assert!(note.is_some_and(|n| n.contains("green") && n.contains("B.tif")));
        // Twin: the red pass is not told as green.
        assert_ne!(seal_words(&Seal::Gone(0, "B.tif".into())).0, "G missing");
        let (words, metal, note) = seal_words(&Seal::Unsupported("AVIF".into()));
        assert_eq!((words.as_str(), metal, note.as_deref()), ("AVIF", Metal::Red, Some("Format not supported (AVIF)")));
    }
}
