//! The brand's own colours, beside the dark appearance's its screens are laid in (`theme::on_black`): the stage's
//! black, its softer words and fainter marks, a demo's edge, and WRAPPED's words, paper, perforations and segments.

use super::Colour;
use gpui::Hsla;

/// The stage's ground, its words a step softer, its rail's marks fainter, and the edge of a demo's frame.
pub const GROUND: Colour = Colour::fixed(0x000000ff);
pub const INK_SOFT: Colour = Colour::fixed(0xffffffb8);
pub const INK_FAINT: Colour = Colour::fixed(0xffffff73);
pub const FRAME_EDGE: Colour = Colour::fixed(0xffffff1f);
/// WRAPPED's: a line read at length, the edge of a print, the perforations' rim and the story's segments not reached.
pub const WORDS: Colour = Colour::fixed(0xfffffff2);
pub const PAPER: Colour = Colour::fixed(0xf4f1eaff);
pub const HOLE_EDGE: Colour = Colour::fixed(0xffffff47);
pub const SEGMENT: Colour = Colour::fixed(0xffffff4d);

/// A colour at `share` of its own alpha.
pub fn faded(v: Colour, share: f32) -> Hsla {
    let colour = super::c(v);
    Hsla { a: colour.a * share, ..colour }
}

#[cfg(test)]
mod tests {
    use super::super::{CANVAS, KEYCAP, PANEL, SELECTED, TEXT, TEXT_SECONDARY, TEXT_TERTIARY, TRACK, c, hex, on_black, on_white};
    use super::*;

    #[test]
    fn a_brand_screen_keeps_the_dark_appearance_s_colours_in_the_light_one() {
        // The starter's, the welcome's and WRAPPED's colours: panel, canvas, keycap, ink, its two softer steps, track.
        let brand = [(PANEL, 0x1a1a1aff), (CANVAS, 0x0d0d0dff), (KEYCAP, 0x252525ff), (TEXT, 0xffffffd8)];
        let brand = brand.into_iter().chain([(TEXT_SECONDARY, 0xffffff8c), (TEXT_TERTIARY, 0xffffff87), (TRACK, 0xffffff27), (SELECTED, 0xffffffff)]);
        for (token, v) in brand {
            assert_eq!(on_white(|| on_black(|| c(token))), hex(v).into(), "{token:?}");
            // Twin: the same token laid in the light appearance outside the stage is another colour.
            assert_ne!(on_white(|| c(token)), hex(v).into(), "{token:?}");
        }
        assert_eq!(on_white(|| c(GROUND)), on_black(|| c(GROUND)), "the brand's own hold in both");
        assert_eq!(faded(GROUND, 0.5).a, 0.5);
    }
}
