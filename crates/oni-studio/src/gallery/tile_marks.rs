//! A tile's marks over its picture: its medal or, under the hand, its medal keys; an RGB frame's seal, a format no reader
//! takes or its JPEG's tag; an original out of reach faded under its state's disc, and where it was or that the cloud
//! keeps it said under the hand.

use crate::ds::marks::{self, Metal};
use crate::ds::Told;
use crate::gallery::medals::TILE_KEY;
use crate::gallery::reading::Seal;
use crate::studio::Studio;
use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, div};
use oni_i18n::tr;
use oni_library::navigator::Computer;
use oni_library::paths;
use oni_library::presence::{Away, Presence};

/// Whether a tile `w` by `h` holds its medal keys inside its picture over less than half its height, so a press beside
/// them still reaches the photo.
pub fn keys_fit(w: f32, h: f32) -> bool {
    3.0 * TILE_KEY + 2.0 * marks::INSET <= w && 2.0 * TILE_KEY <= h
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
    /// Photo `i`'s marks on its `w` by `h` tile, `group` its hover's: medal or keys, seal or tag, an absence's disc.
    pub(crate) fn tile_marks(&self, i: usize, (w, h): (f32, f32), group: SharedString, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(path) = self.paths.get(i) else { return Vec::new() };
        let away = self.gallery.away.get(path).copied();
        let mut out = Vec::new();
        if away.is_none() && self.gallery.cloud.contains(path) {
            let cloud = div().id(SharedString::from(format!("tile-{i}-cloud"))).absolute().inset_0();
            out.push(cloud.told(tr("In the cloud: opening it downloads it")).into_any_element());
        }
        if let Some(badge) = self.tile_badge(path, group.clone()) {
            out.push(badge.into_any_element());
        }
        if !self.gallery.trash_open && away.is_none() && keys_fit(w, h) {
            out.push(self.tile_keys(i, group.clone(), cx).into_any_element());
        }
        let corner = |d: gpui::Div| d.absolute().right(gpui::px(marks::INSET)).bottom(gpui::px(marks::INSET));
        if let Some(seal) = self.gallery.seals.get(path) {
            let (words, metal, note) = seal_words(seal);
            let seal = div().id(SharedString::from(format!("tile-{i}-seal"))).child(marks::seal(words, metal));
            out.push(corner(div()).child(match note { Some(n) => seal.told(n), None => seal }).into_any_element());
        } else if let Some(tag) = self.gallery.companions.get(path) {
            out.push(corner(div()).child(marks::tag(tag.clone())).into_any_element());
        }
        if let Some(presence) = away {
            let (note, glyph) = away_words(presence, path, &Computer::system());
            let disc = div().id(SharedString::from(format!("tile-{i}-away"))).child(marks::disc(glyph)).told(note);
            out.push(div().absolute().right(gpui::px(marks::INSET)).top(gpui::px(marks::INSET)).child(disc).into_any_element());
        }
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
