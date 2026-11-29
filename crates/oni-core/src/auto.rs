//! The automatic modes Settings lays on a roll: each photo's own balance, then its own White point, read on the photo as
//! the step that writes the roll leaves it and laid in that step, shown on their controls.

use crate::balance::{self, Auto, Outcome};
use oni_settings::PipelineSettings;

/// The automatic modes a roll takes: Auto White Point on or off, and the balance's choice, `None` for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    pub white: bool,
    pub balance: Option<Auto>,
}

impl Modes {
    pub const OFF: Modes = Modes { white: false, balance: None };

    pub fn any(self) -> bool {
        self.white || self.balance.is_some()
    }
}

/// The readings the automatic modes take on a photo, each `None` where its frame reads nothing.
pub trait Reads {
    fn balance(&self, path: &str, s: &PipelineSettings) -> Option<Outcome>;
    /// The White point that lays the photo's lights on white.
    fn white_point(&self, path: &str, s: &PipelineSettings) -> Option<f32>;
}

/// Lighting's White point laid, nothing else moved: what Lighting's Auto key writes.
pub fn whitened(s: &PipelineSettings, white: f32) -> PipelineSettings {
    let mut out = s.clone();
    out.print.white_point = white;
    out
}

/// What the modes found on one photo: its balance's outcome with the choice that lays it, then its White point read on
/// the photo that balance turned; each `None` where its mode is off or its frame reads nothing.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub balance: Option<(Outcome, Auto)>,
    pub white: Option<f32>,
}

impl Found {
    /// The photo read as the modes ask: its balance first, as the white is read on the light the balance turns.
    pub fn read(path: &str, s: &PipelineSettings, modes: Modes, reads: &dyn Reads) -> Found {
        let balance = modes.balance.and_then(|auto| Some((reads.balance(path, s)?, auto)));
        let white = modes.white.then(|| reads.white_point(path, &Found { balance: balance.clone(), white: None }.laid(s))).flatten();
        Found { balance, white }
    }

    /// The photo with what was found laid; a part found nothing leaves as it was.
    pub fn laid(&self, s: &PipelineSettings) -> PipelineSettings {
        let balanced = self.balance.as_ref().map_or_else(|| s.clone(), |(o, auto)| balance::pressed(o, s, *auto));
        match self.white {
            Some(white) => whitened(&balanced, white),
            None => balanced,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;
    use std::cell::RefCell;

    /// Each photo reads its own light and its own lights, and the white is read on the balance laid.
    struct Photos {
        balanced_seen: RefCell<Vec<[f32; 3]>>,
    }

    impl Reads for Photos {
        fn balance(&self, path: &str, _: &PipelineSettings) -> Option<Outcome> {
            let f = if path == "a" { 0.3 } else { -0.2 };
            Some(Outcome { reference: None, filters: [f, 0.0, -f] })
        }

        fn white_point(&self, path: &str, s: &PipelineSettings) -> Option<f32> {
            self.balanced_seen.borrow_mut().push(s.print.filters());
            match path {
                "a" => Some(0.12),
                "b" => Some(-0.05),
                _ => None,
            }
        }
    }

    #[test]
    fn each_photo_takes_its_own_balance_then_its_own_white_and_a_photo_reading_nothing_keeps_the_roll_s() {
        let mut rest = PipelineSettings::rest(ConversionMode::Negative, true);
        rest.print.exposure = 0.4;
        let reads = Photos { balanced_seen: RefCell::new(Vec::new()) };
        let modes = Modes { white: true, balance: Some(Auto::Neutral) };
        let laid = |p: &str, modes: Modes| Found::read(p, &rest, modes, &reads).laid(&rest);
        let [a, b, c] = ["a", "b", "c"].map(|p| laid(p, modes));
        assert_eq!((a.print.white_point, b.print.white_point), (0.12, -0.05));
        assert_eq!((a.print.exposure, b.print.exposure), (0.4, 0.4), "Exposure stays where it was");
        assert_ne!(a.print.filters(), b.print.filters(), "each photo its own balance");
        assert_eq!(c.print.white_point, rest.print.white_point);
        assert_eq!(reads.balanced_seen.borrow()[0], a.print.filters(), "the white is read on the photo the balance turned");
        // Twins: the modes off leave the photo whole; the balance off leaves its filters.
        assert_eq!(laid("a", Modes::OFF), rest);
        let unbalanced = laid("a", Modes { white: true, balance: None });
        assert_eq!(unbalanced.print.filters(), rest.print.filters());
        assert_ne!(unbalanced.print.white_point, rest.print.white_point);
    }
}
