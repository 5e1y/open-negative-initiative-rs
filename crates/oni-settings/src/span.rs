//! Where a negative's whites stand past the black its base laid: each channel on its own lights, or its film's spans
//! scaled onto the longest channel. A reference keeps what they are placed from, so no pick reads a width it laid.

use crate::frame::{Lights, RollReference, Whites};

/// The narrowest span a channel may keep, a share of the measured window: below it the channel is flat.
pub const MINIMUM_SPAN: f32 = 0.02;

/// Each channel's white, a share of the axis: on its light, or on `film`'s spans over `black`, scaled together so the
/// longest channel reaches its light; never nearer its black than `MINIMUM_SPAN` nor past the axis' end.
pub fn placed_on(whites: Whites, black: [f32; 3], film: [f32; 3], lights: [f32; 3]) -> [f32; 3] {
    let scale = (0..3).map(|c| (lights[c] - black[c]).max(MINIMUM_SPAN) / film[c].max(MINIMUM_SPAN)).fold(0.0f32, f32::max);
    [0, 1, 2].map(|c| {
        let white = match whites {
            Whites::Extremes => lights[c],
            _ => black[c] + film[c] * scale,
        };
        white.max(black[c] + MINIMUM_SPAN).min(1.0)
    })
}

/// `reference` with its whites placed anew over its black, from its film and what was read for it alone: whatever was
/// picked or chosen before leaves no trace. The film's spans stand as they are while no light is read.
pub fn placed(reference: RollReference) -> RollReference {
    let black = reference.black;
    let over = |spans: [f32; 3]| [0, 1, 2].map(|c| black[c] + spans[c]);
    let linked = reference.linked() == Some(true);
    let own = reference.own.filter(|_| !linked || reference.whites.is_read());
    let lights = own.map(|o| o.lights).or(reference.lights.map(|l| match l {
        Lights::At(lights) => lights,
        Lights::Over(spans) => over(spans),
    }));
    // A photo that says nothing of its spreads stands on its film's.
    let read = own.filter(|_| !linked).map(|o| o.spreads).or(reference.spreads).and_then(|s| s.of(reference.whites));
    let white = match (lights, read.or(reference.film)) {
        (Some(lights), Some(spans)) => placed_on(reference.whites, black, spans, lights),
        (Some(lights), None) => placed_on(Whites::Extremes, black, [1.0; 3], lights),
        (None, Some(film)) => placed_on(Whites::Extremes, black, film, over(film)),
        // A reference no format before 97 migrated, whose whites are all it says of itself.
        (None, None) => placed_on(Whites::Extremes, black, [1.0; 3], reference.white),
    };
    RollReference { white, ..reference }
}

/// `roll` as the frame that stood on `was` takes it: the frame keeps what it read of itself and whether it stands alone.
pub fn kept_by(roll: &RollReference, was: Option<&RollReference>) -> RollReference {
    let (own, alone) = was.map_or((None, false), |w| (w.own, w.alone));
    if (own, alone) == (roll.own, roll.alone) { roll.clone() } else { placed(RollReference { own, alone, ..roll.clone() }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::{Own, Spreads};

    const BLACK: [f32; 3] = [0.2, 0.25, 0.3];

    fn roll() -> RollReference {
        let spreads = |r: f32| Some(Spreads { camps: Some([r, r]), ..Default::default() });
        let own = Own { black: BLACK, lights: [0.5, 0.6, 0.6], spreads: spreads(0.8).unwrap() };
        RollReference { black: BLACK, film: Some([0.3; 3]), whites: Whites::Camps, own: Some(own), lights: Some(Lights::Over([0.4; 3])), spreads: spreads(0.9), ..Default::default() }
    }

    fn spans(r: RollReference) -> [f32; 3] {
        let r = placed(r);
        [0, 1, 2].map(|c| r.white[c] - r.black[c])
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|c| (a[c] - b[c]).abs() < 1e-6)
    }

    /// A linked frame stands on its roll's proportions, one put back alone on its own, and one whose roll read nothing too;
    /// the longest channel reaches the frame's own light either way.
    #[test]
    fn a_frame_stands_on_its_roll_s_reading_or_on_its_own() {
        let linked = spans(roll());
        assert!(near(linked, [0.315, 0.35, 0.315]), "{linked:?}");
        let unread = spans(RollReference { own: None, ..roll() });
        assert!(near(unread, [0.4, 0.4 / 0.9, 0.4]), "on the roll's lights until its own are read: {unread:?}");
        let alone = spans(RollReference { alone: true, ..roll() });
        assert!(near(alone, [0.3, 0.375, 0.3]), "{alone:?}");
        let single = RollReference { lights: None, spreads: None, ..roll() };
        assert_eq!((single.linked(), spans(single.clone())), (None, alone));
        // Twins: read for its lights alone, the roll shares them with Extremes and no spread with the camps.
        let lit = RollReference { spreads: None, ..roll() };
        assert_eq!((lit.linked(), spans(lit.clone())), (None, alone));
        let extremes = RollReference { whites: Whites::Extremes, ..lit };
        assert!(extremes.linked() == Some(true) && near(spans(extremes), [0.4; 3]), "the roll's lights whole");
    }

    /// A frame waits on its own reading only where its whites stand on it, and again once its black moved.
    #[test]
    fn a_frame_waits_on_its_own_reading_where_it_stands_on_it() {
        assert!(!roll().unread());
        let moved = RollReference { black: [0.21; 3], ..roll() };
        let extremes = RollReference { whites: Whites::Extremes, ..moved.clone() };
        assert!(moved.unread() && !extremes.unread() && RollReference { alone: true, ..extremes }.unread());
        assert!(RollReference { lights: None, ..moved.clone() }.unread());
        assert!(!RollReference { lights: None, awaiting_base: true, ..moved.clone() }.unread());
        assert!(!RollReference { lights: None, whites: Whites::Film, ..moved }.unread());
    }

    /// A frame and a roll read by a build that never straightened the film are read again once their whites stand there, the
    /// roll sharing nothing meanwhile; what they stood on is as it was.
    #[test]
    fn a_reading_without_the_film_straightened_is_made_again() {
        let camps = Spreads { camps: Some([0.8; 2]), jury: Some([0.8; 2]), ..Default::default() };
        let read = |spreads: Spreads| RollReference { own: roll().own.map(|o| Own { spreads, ..o }), spreads: Some(spreads), ..roll() };
        let on = |r: RollReference| RollReference { whites: Whites::Straightened, ..r };
        let older = read(camps);
        assert!(!older.unread() && older.linked() == Some(true));
        assert!(on(older.clone()).unread() && on(older).linked().is_none());
        // Twins: one read by this build waits on nothing, nor does a photo that said nothing to any.
        let whole = on(read(Spreads { straightened: Some([0.9; 2]), ..camps }));
        assert!(!whole.unread() && whole.linked() == Some(true) && near(spans(whole), [0.315, 0.35, 0.315]));
        assert!(!on(read(Spreads::default())).unread());
    }

    #[test]
    fn a_frame_keeps_its_own_reading_as_its_roll_moves() {
        let frame = RollReference { alone: true, ..roll() };
        let moved = placed(RollReference { own: None, whites: Whites::Extremes, ..roll() });
        let on = kept_by(&moved, Some(&frame));
        assert_eq!((on.own, on.alone, on.whites, on.white), (frame.own, true, Whites::Extremes, frame.own.unwrap().lights));
        // Twin: one that never read anything takes the roll whole.
        assert_eq!(kept_by(&moved, None), moved);
    }
}
