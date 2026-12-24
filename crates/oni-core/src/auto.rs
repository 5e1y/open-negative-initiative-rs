//! The automatic modes Settings sets: each photo's own White point, read as the step that writes its roll leaves it and
//! laid in that step, and its balance's choice, laid as it opens; shown on their controls, a photo's rest lays them again.

pub mod paper_white;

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
    /// The White point that would lay the photo's lights on the screen's white, which `whitened` aims from.
    fn white_point(&self, path: &str, s: &PipelineSettings) -> Option<f32>;
}

/// Whether Auto White Point serves the photo: a digital photo takes none, its white its sensor's saturation, so a film
/// or an exposure laid on it later clips no light a reading placed (owner's call).
pub fn whitens(s: &PipelineSettings) -> bool {
    !s.mode.is_digital()
}

/// The photo's lights laid on a photo paper's white, `white` being its reading: what Lighting's Auto key writes.
pub fn whitened(s: &PipelineSettings, white: f32) -> PipelineSettings {
    paper_white::laid(s, white)
}

/// The reading a photo stands on until its own lights are read: its film's whites taken for them, on the screen's white.
pub const ASSUMED: f32 = 0.0;

/// How far a stored handle may lie from the one the reading lays and still be it: a stored value's rounding.
const LAID: f32 = 1e-5;

/// Whether the photo's White point and Exposure are those Auto White Point laid from its reading, no hand's since.
pub fn stands(s: &PipelineSettings) -> bool {
    let on = |white: f32| {
        let laid = whitened(s, white).print;
        (laid.white_point - s.print.white_point).abs() < LAID && (laid.exposure - s.print.exposure).abs() < LAID
    };
    whitens(s) && s.auto_white_point.is_some_and(on)
}

/// Whether the photo's automatic White point still waits on its own lights being read.
pub fn waits(s: &PipelineSettings) -> bool {
    s.auto_white_point == Some(ASSUMED) && stands(s)
}

/// The photo once its film's black or whites moved under it: an automatic White point waits on its lights being read
/// there while the mode is on, one the hand set stays.
pub fn waiting(s: PipelineSettings, modes: Modes) -> PipelineSettings {
    if modes.white && stands(&s) { Found { balance: None, white: Some(ASSUMED) }.laid(&s) } else { s }
}

/// A photo joining a roll with its White point and Exposure at rest, given the automatic White point its lights are then
/// read for; one a hand moved stays.
pub fn joined(s: PipelineSettings, modes: Modes) -> PipelineSettings {
    let rests = s.print.white_point == 0.0 && s.print.exposure == 0.0;
    let white = (modes.white && whitens(&s) && rests).then_some(ASSUMED);
    Found { balance: None, white }.laid(&s)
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
        Found { balance, white: s.auto_white_point.filter(|_| modes.white && whitens(s)) }
    }

    /// The photo's White point read as the modes ask; its balance is read as it opens.
    pub fn read(path: &str, s: &PipelineSettings, modes: Modes, reads: &dyn Reads) -> Found {
        Found { balance: None, white: (modes.white && whitens(s)).then(|| reads.white_point(path, s)).flatten() }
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
    rest_white_under(rested, read, Modes::current())
}

/// `rest_white` under `modes`: none laid with Auto White Point off, nor on a photo it does not serve.
pub(crate) fn rest_white_under(rested: PipelineSettings, read: Option<f32>, modes: Modes) -> PipelineSettings {
    match read.filter(|_| modes.white && whitens(&rested)) {
        Some(white) => PipelineSettings { auto_white_point: Some(white), ..whitened(&rested, white) },
        None => rested,
    }
}

/// What every reset and Compare's before land on: the photo's imported state with what the modes on found on it laid,
/// the findings that serve it kept for the next rest.
pub fn rested(s: &PipelineSettings, modes: Modes) -> PipelineSettings {
    let block = PipelineSettings { balance_filters: s.balance_filters, auto_white_point: s.auto_white_point.filter(|_| whitens(s)), ..imported(s) };
    // Read on the photo at rest: the film it leaves may take no balance where the one it rests on does.
    Found::kept(&block, modes).laid(&block)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;

    #[test]
    fn a_digital_photo_takes_no_auto_white_point_from_a_reading_a_rest_or_one_it_kept() {
        let on = Modes { white: true, balance: None };
        let taken = |mode: ConversionMode| {
            let rest = PipelineSettings::rest(mode, true);
            let read = Found::read("a", &rest, on, &Photos).laid(&rest).print.white_point;
            let rest_laid = rest_white_under(rest.clone(), Some(0.2), on);
            // A photo an earlier reading laid, the hand's Exposure on it: its rest returns to what the modes find.
            let once = PipelineSettings { auto_white_point: Some(0.2), ..whitened(&rest, 0.2) };
            let back = rested(&crate::knob::Knob::Exposure.set(&once, 0.5), on);
            (read, rest_laid.print.white_point, rest_laid.auto_white_point, back.print.white_point, back.auto_white_point)
        };
        let at_rest = PipelineSettings::rest(ConversionMode::Digital, true).print.white_point;
        assert_eq!(taken(ConversionMode::Digital), (at_rest, at_rest, None, at_rest, None));
        // Twin: a negative takes each of the three.
        let at = |white: f32| whitened(&PipelineSettings::rest(ConversionMode::Negative, true), white).print.white_point;
        assert_eq!(taken(ConversionMode::Negative), (at(0.12), at(0.2), Some(0.2), at(0.2), Some(0.2)));
        assert!(whitens(&PipelineSettings::rest(ConversionMode::Positive, true)), "a slide is served as a negative is");
        // Twin: Settings' Auto White Point off, a negative's rest lays no reading kept for it.
        let negative = PipelineSettings::rest(ConversionMode::Negative, true);
        assert_eq!(rest_white_under(negative.clone(), Some(0.2), Modes::OFF), negative);
    }

    /// A White point the modes laid waits on the photo's lights once its film moves under it; one the hand moved, or its
    /// Exposure, stays, as does one laid before the modes held the photo's greys.
    #[test]
    fn an_automatic_white_waits_on_its_lights_as_the_film_moves_and_the_hand_s_stays() {
        let on = Modes { white: true, balance: None };
        let rest = PipelineSettings::rest(ConversionMode::Negative, true);
        let laid = |white: f32| Found { balance: None, white: Some(white) }.laid(&rest);
        let read = laid(0.12);
        assert!(stands(&read) && !waits(&read));
        assert_eq!(waiting(read.clone(), on), laid(ASSUMED));
        assert_eq!(waiting(read.clone(), Modes::OFF), read, "twin: with the mode off nothing is read again");
        assert!(waits(&laid(ASSUMED)));
        assert_eq!(joined(rest.clone(), on), laid(ASSUMED));
        // Twins: each move of the hand, and a photo laid before, keep all they have.
        let white = crate::knob::Knob::WhitePoint.set(&read, -0.2);
        let exposed = crate::knob::Knob::Exposure.set(&read, 0.2);
        let before = PipelineSettings { auto_white_point: Some(0.12), print: oni_settings::tone::Print { white_point: 0.12, ..rest.print }, ..rest.clone() };
        for s in [white, exposed, before, rest.clone()] {
            assert_eq!(waiting(s.clone(), on), s);
        }
        let moved = crate::knob::Knob::Exposure.set(&rest, 0.2);
        assert_eq!((joined(moved.clone(), on), joined(rest.clone(), Modes::OFF)), (moved, rest));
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
        assert_eq!((&a.print, &b.print), (&whitened(&rest, 0.12).print, &whitened(&rest, -0.05).print));
        assert!(a.print.white_point != b.print.white_point, "twin: each its own");
        assert_eq!((a.print.exposure, b.print.exposure), (0.4, 0.4), "Exposure stays where it was");
        assert_eq!((a.print.filters(), a.balance_mode), (rest.print.filters(), None), "the balance waits on the photo's opening");
        assert_eq!(c.print.white_point, rest.print.white_point);
        // Twin: the white off leaves the photo whole.
        assert_eq!(laid("a", Modes { white: false, ..modes }), rest);
    }

    /// A digital photo reset off a black and white film, which takes no balance, rests on the choice its own film takes: a
    /// second reset moves nothing.
    #[test]
    fn a_reset_off_a_black_and_white_film_ends_in_one() {
        let rest = PipelineSettings::rest(ConversionMode::Digital, true);
        let stock = oni_settings::film::stocks().iter().filter_map(|k| k.film).find(|f| rest.on_stock(*f).is_monochrome()).expect("a black and white film");
        let modes = Modes { white: false, balance: Some(Auto::Original) };
        let once = rested(&rest.on_stock(stock), modes);
        assert!(!once.is_monochrome() && once.auto_balance_mode() == Some(Auto::Original));
        assert_eq!(rested(&once, modes), once);
        // Twin: before its reset it takes none.
        assert_eq!(Found::kept(&rest.on_stock(stock), modes).balance, None);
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
