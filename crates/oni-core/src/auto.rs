//! The automatic modes Settings sets: each photo's own White point, read as the step that writes its roll leaves it and
//! laid in that step, and its balance's choice, laid as it opens; shown on their controls, a photo's rest lays them again.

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

/// The reading Auto White Point takes on a photo, `None` where its frame reads nothing.
pub trait Reads {
    /// The White point that lays the photo's lights on white.
    fn white_point(&self, path: &str, s: &PipelineSettings) -> Option<f32>;
}

/// Lighting's White point laid, nothing else moved: what Lighting's Auto key writes.
pub fn whitened(s: &PipelineSettings, white: f32) -> PipelineSettings {
    let mut out = s.clone();
    out.print.white_point = white;
    out
}

/// What the modes lay on one photo: its balance's outcome with the choice that lays it, and its White point; each `None`
/// where its mode is off or its frame reads nothing.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub balance: Option<(Outcome, Auto)>,
    pub white: Option<f32>,
}

impl Found {
    /// What the photo keeps of what the modes found on it, for the modes on: its key's correction under the balance's
    /// choice, its White point found when its roll was prepared.
    pub fn kept(s: &PipelineSettings, modes: Modes) -> Found {
        let balance = modes.balance.filter(|_| balance::automatic(s)).and_then(|auto| {
            let filters = if auto == Auto::Original { [0.0; 3] } else { s.balance_filters? };
            Some((Outcome { reference: None, filters }, auto))
        });
        Found { balance, white: s.auto_white_point.filter(|_| modes.white) }
    }

    /// The photo's White point read as the modes ask; its balance is read as it opens.
    pub fn read(path: &str, s: &PipelineSettings, modes: Modes, reads: &dyn Reads) -> Found {
        Found { balance: None, white: modes.white.then(|| reads.white_point(path, s)).flatten() }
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

/// A rest's White point laid on `read`, the reading kept for the photo as it rests, while Settings keeps Auto White Point
/// on: the photo's own rest then, as a Prepare's finding is; with none, the rest as it was.
pub fn rest_white(rested: PipelineSettings, read: Option<f32>) -> PipelineSettings {
    match read.filter(|_| Modes::current().white) {
        Some(white) => PipelineSettings { auto_white_point: Some(white), ..whitened(&rested, white) },
        None => rested,
    }
}

/// A digital photo whose White point was never laid, while `modes` keep Auto White Point on: its White point at its rest,
/// no reading laid.
pub fn white_unlaid(s: &PipelineSettings, modes: Modes) -> bool {
    let rest = PipelineSettings::rest(s.mode, s.decoded_from_mosaic).print.white_point;
    s.mode.is_digital() && s.auto_white_point.is_none() && s.print.white_point == rest && modes.white
}

/// `white_unlaid`'s photo opened on `read`, as a Prepare once laid it; none for any other, or reading nothing.
pub fn opened_white(s: &PipelineSettings, read: Option<f32>, modes: Modes) -> Option<PipelineSettings> {
    let white = read.filter(|_| white_unlaid(s, modes))?;
    Some(PipelineSettings { auto_white_point: Some(white), ..whitened(s, white) })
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

    #[test]
    fn a_digital_photo_never_white_pointed_opens_on_its_reading_while_the_mode_is_on() {
        let on = Modes { white: true, balance: None };
        let rest = PipelineSettings::rest(ConversionMode::Digital, true);
        let opened = opened_white(&rest, Some(0.2), on).expect("laid");
        assert_eq!((opened.auto_white_point, opened.print.white_point), (Some(0.2), 0.2));
        // Twin: the mode off at the opening lays nothing, nor on a White point the hand moved, one laid, or a negative.
        assert!(opened_white(&rest, Some(0.2), Modes::OFF).is_none());
        let mut moved = rest.clone();
        moved.print.white_point = 0.1;
        assert!(opened_white(&moved, Some(0.2), on).is_none());
        assert!(opened_white(&opened, Some(0.3), on).is_none());
        assert!(opened_white(&PipelineSettings::rest(ConversionMode::Negative, true), Some(0.2), on).is_none());
    }

    /// Each photo reads its own lights; none reads a balance, read as it opens instead.
    struct Photos;

    impl Reads for Photos {
        fn white_point(&self, path: &str, _: &PipelineSettings) -> Option<f32> {
            match path {
                "a" => Some(0.12),
                "b" => Some(-0.05),
                _ => None,
            }
        }
    }

    #[test]
    fn each_photo_takes_its_own_white_and_a_photo_reading_nothing_keeps_the_roll_s() {
        let mut rest = PipelineSettings::rest(ConversionMode::Negative, true);
        rest.print.exposure = 0.4;
        let modes = Modes { white: true, balance: Some(Auto::Warm) };
        let laid = |p: &str, modes: Modes| Found::read(p, &rest, modes, &Photos).laid(&rest);
        let [a, b, c] = ["a", "b", "c"].map(|p| laid(p, modes));
        assert_eq!((a.print.white_point, b.print.white_point), (0.12, -0.05));
        assert_eq!((a.print.exposure, b.print.exposure), (0.4, 0.4), "Exposure stays where it was");
        assert_eq!((a.print.filters(), a.balance_mode), (rest.print.filters(), None), "the balance waits on the photo's opening");
        assert_eq!(c.print.white_point, rest.print.white_point);
        // Twin: the white off leaves the photo whole.
        assert_eq!(laid("a", Modes { white: false, ..modes }), rest);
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
        let unread = PipelineSettings { balance_filters: None, ..edited.clone() };
        let original = rested(&unread, Modes { white: true, balance: Some(Auto::Original) });
        assert_eq!((original.print.filters(), original.auto_balance_mode()), ([0.0; 3], Some(Auto::Original)), "Settings' Original, read or not");
        let slide = PipelineSettings { mode: ConversionMode::Positive, ..edited.clone() };
        assert_eq!(rested(&slide, both).auto_balance_mode(), None, "a slide's rest lays no automatic balance");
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
