//! The automatic modes Settings lays at the end of each Prepare the Roll: each photo's own balance, then its own
//! Lighting, read on the photo as the Prepare wrote it and laid in the Prepare's step, shown on their controls.

use crate::balance::{self, Auto, Outcome};
use oni_settings::PipelineSettings;

/// The automatic modes a Prepare ends with: Auto Lighting on or off, and the balance's choice, `None` for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    pub lighting: bool,
    pub balance: Option<Auto>,
}

impl Modes {
    pub const OFF: Modes = Modes { lighting: false, balance: None };

    pub fn any(self) -> bool {
        self.lighting || self.balance.is_some()
    }
}

/// The readings the automatic modes take on a photo, each `None` where its frame reads nothing.
pub trait Reads {
    fn balance(&self, path: &str, s: &PipelineSettings) -> Option<Outcome>;
    /// Auto Lighting's White point and Exposure.
    fn lighting(&self, path: &str, s: &PipelineSettings) -> Option<(f32, f32)>;
}

/// Lighting's White point and Exposure laid, nothing else moved: what Lighting's Auto key writes.
pub fn lit(s: &PipelineSettings, (white, stops): (f32, f32)) -> PipelineSettings {
    let mut out = s.clone();
    (out.print.white_point, out.print.exposure) = (white, stops);
    out
}

/// What the modes found on one photo: its balance's outcome with the choice that lays it, then its Lighting read on the
/// photo that balance turned; each `None` where its mode is off or its frame reads nothing.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub balance: Option<(Outcome, Auto)>,
    pub lighting: Option<(f32, f32)>,
}

impl Found {
    /// The photo read as the modes ask: its balance first, as Lighting reads the light the balance turns.
    pub fn read(path: &str, s: &PipelineSettings, modes: Modes, reads: &dyn Reads) -> Found {
        let balance = modes.balance.and_then(|auto| reads.balance(path, s).map(|o| (o, auto)));
        let lighting = modes.lighting.then(|| reads.lighting(path, &Found { balance: balance.clone(), lighting: None }.laid(s))).flatten();
        Found { balance, lighting }
    }

    /// The photo with what was found laid; a part found nothing leaves as it was.
    pub fn laid(&self, s: &PipelineSettings) -> PipelineSettings {
        let balanced = self.balance.as_ref().map_or_else(|| s.clone(), |(o, auto)| balance::pressed(o, s, *auto));
        match self.lighting {
            Some(found) => lit(&balanced, found),
            None => balanced,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;
    use std::cell::RefCell;

    /// Each photo reads its own light and its own lights, and the lighting is read on the balance laid.
    struct Photos {
        balanced_seen: RefCell<Vec<[f32; 3]>>,
    }

    impl Reads for Photos {
        fn balance(&self, path: &str, _: &PipelineSettings) -> Option<Outcome> {
            let f = if path == "a" { 0.3 } else { -0.2 };
            Some(Outcome { reference: None, filters: [f, 0.0, -f] })
        }

        fn lighting(&self, path: &str, s: &PipelineSettings) -> Option<(f32, f32)> {
            self.balanced_seen.borrow_mut().push(s.print.filters());
            match path {
                "a" => Some((0.12, 0.8)),
                "b" => Some((-0.05, -0.4)),
                _ => None,
            }
        }
    }

    #[test]
    fn each_photo_takes_its_own_balance_then_its_own_lighting_and_a_photo_reading_nothing_keeps_the_prepare_s() {
        let rest = PipelineSettings::rest(ConversionMode::Negative, true);
        let reads = Photos { balanced_seen: RefCell::new(Vec::new()) };
        let modes = Modes { lighting: true, balance: Some(Auto::Neutral) };
        let laid = |p: &str, modes: Modes| Found::read(p, &rest, modes, &reads).laid(&rest);
        let [a, b, c] = ["a", "b", "c"].map(|p| laid(p, modes));
        assert_eq!((a.print.white_point, a.print.exposure), (0.12, 0.8));
        assert_eq!((b.print.white_point, b.print.exposure), (-0.05, -0.4));
        assert_ne!(a.print.filters(), b.print.filters(), "each photo its own balance");
        assert_eq!((c.print.white_point, c.print.exposure), (rest.print.white_point, rest.print.exposure));
        assert_eq!(reads.balanced_seen.borrow()[0], a.print.filters(), "Lighting reads the photo the balance turned");
        // Twins: the modes off leave the Prepare's photo whole; the balance off leaves its filters.
        assert_eq!(laid("a", Modes::OFF), rest);
        let unbalanced = laid("a", Modes { lighting: true, balance: None });
        assert_eq!(unbalanced.print.filters(), rest.print.filters());
        assert_ne!(unbalanced.print.white_point, rest.print.white_point);
    }
}
