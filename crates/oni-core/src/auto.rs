//! The automatic modes Settings lays on a roll: each photo's own balance, then its own White point, read on the photo as
//! the step that writes the roll leaves it and laid in that step, shown on their controls; a photo's rest lays them again.

use crate::balance::{self, Auto, Outcome};
use crate::parameters::imported;
use oni_settings::PipelineSettings;
use std::sync::atomic::{AtomicU8, Ordering};

/// The automatic modes a roll takes: Auto White Point on or off, and the balance's choice, `None` for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    pub white: bool,
    pub balance: Option<Auto>,
}

/// Settings' modes, which every rest reads: none until the app lays its own.
static CURRENT: AtomicU8 = AtomicU8::new(0);

impl Modes {
    pub const OFF: Modes = Modes { white: false, balance: None };

    pub fn any(self) -> bool {
        self.white || self.balance.is_some()
    }

    /// The modes Settings holds, which a photo's rest lays.
    pub fn current() -> Modes {
        Modes::of_bits(CURRENT.load(Ordering::Relaxed))
    }

    /// These modes as the ones Settings holds.
    pub fn make_current(self) {
        CURRENT.store(self.bits(), Ordering::Relaxed);
    }

    /// Auto White Point in the low bit, the balance's place in `Auto::ALL` past one above it, none at zero.
    fn bits(self) -> u8 {
        let balance = self.balance.and_then(|a| Auto::ALL.iter().position(|b| *b == a)).map_or(0, |i| i as u8 + 1);
        u8::from(self.white) | balance << 1
    }

    fn of_bits(bits: u8) -> Modes {
        let balance = (bits >> 1).checked_sub(1).and_then(|i| Auto::ALL.get(usize::from(i)).copied());
        Modes { white: bits & 1 == 1, balance }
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
    /// What the photo keeps of what the modes found on it, for the modes on: its key's correction under the balance's
    /// choice, its White point found when its roll was prepared.
    pub fn kept(s: &PipelineSettings, modes: Modes) -> Found {
        let balance = modes.balance.zip(s.balance_filters).map(|(auto, filters)| (Outcome { reference: None, filters }, auto));
        Found { balance, white: s.auto_white_point.filter(|_| modes.white) }
    }

    /// The photo read as the modes ask: its balance first, as the white is read on the light the balance turns.
    pub fn read(path: &str, s: &PipelineSettings, modes: Modes, reads: &dyn Reads) -> Found {
        let balance = modes.balance.and_then(|auto| Some((reads.balance(path, s)?, auto)));
        let white = modes.white.then(|| reads.white_point(path, &Found { balance: balance.clone(), white: None }.laid(s))).flatten();
        Found { balance, white }
    }

    /// The photo with what was found laid, the White point kept for its rest; a part found nothing leaves as it was.
    pub fn laid(&self, s: &PipelineSettings) -> PipelineSettings {
        let balanced = self.balance.as_ref().map_or_else(|| s.clone(), |(o, auto)| balance::pressed(o, s, *auto));
        match self.white {
            Some(white) => PipelineSettings { auto_white_point: Some(white), ..whitened(&balanced, white) },
            None => balanced,
        }
    }
}

/// What every reset and Compare's before land on: the photo's imported state with what the modes on found on it laid,
/// its findings kept for the next rest.
pub fn rested(s: &PipelineSettings, modes: Modes) -> PipelineSettings {
    let block = PipelineSettings { balance_filters: s.balance_filters, auto_white_point: s.auto_white_point, ..imported(s) };
    Found::kept(s, modes).laid(&block)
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

    #[test]
    fn a_photo_rests_on_what_the_modes_on_found_and_lays_no_mode_settings_turned_off() {
        let rest = PipelineSettings::rest(ConversionMode::Negative, true);
        let found = Found { balance: Some((Outcome { reference: None, filters: [0.3, 0.0, -0.3] }, Auto::Warm)), white: Some(0.07) };
        let prepared = found.laid(&rest);
        let mut edited = crate::knob::Knob::Exposure.set(&prepared, 0.6);
        edited = crate::knob::Knob::WhitePoint.set(&edited, -0.2);
        edited = crate::knob::Knob::Temperature.set(&edited, 0.4);
        let both = Modes { white: true, balance: Some(Auto::Warm) };
        assert_eq!(rested(&edited, both), prepared, "the rest is the photo as its roll's modes laid it");
        let soft = rested(&edited, Modes { white: true, balance: Some(Auto::Soft) });
        assert_eq!((soft.print.filters(), soft.auto_balance_mode()), ([0.15, 0.0, -0.15], Some(Auto::Soft)), "another choice lays itself on the same correction");
        // Twins: the modes off rest on the bare rest, their findings kept, so turning them on again lays them again.
        let off = rested(&edited, Modes::OFF);
        assert_eq!((off.print.white_point, off.print.filters(), off.print.exposure), (rest.print.white_point, rest.print.filters(), rest.print.exposure));
        assert_eq!((off.balance_filters, off.auto_white_point), (Some([0.3, 0.0, -0.3]), Some(0.07)));
        assert_eq!(rested(&off, both), prepared);
        // A photo whose roll found nothing rests on the bare rest whatever the modes.
        assert_eq!(rested(&crate::knob::Knob::WhitePoint.set(&rest, -0.2), both), rest);
    }

    #[test]
    fn settings_modes_read_back_as_they_were_laid() {
        let mut every = vec![Modes::OFF, Modes { white: true, balance: None }];
        every.extend(Auto::ALL.into_iter().flat_map(|a| [false, true].map(|white| Modes { white, balance: Some(a) })));
        for modes in &every {
            assert_eq!(Modes::of_bits(modes.bits()), *modes);
        }
        // Twin: every set of modes is its own.
        let bits: std::collections::BTreeSet<u8> = every.iter().map(|m| m.bits()).collect();
        assert_eq!(bits.len(), every.len());
        assert_eq!(Modes::current(), Modes::OFF, "none before the app lays its own");
    }
}
