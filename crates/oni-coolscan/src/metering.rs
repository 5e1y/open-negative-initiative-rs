//! The exposure a strip is scanned at: the driver's own metering, then room for the bare film.

use crate::area::Reach;
use crate::coolscan::loaded;
use crate::room::{self, Step};
use crate::{Error, Exposure, Job};
use nkscan::protocol::data::Rect;
use nkscan::protocol::decode::Samples;
use nkscan::protocol::window::Channel;
use nkscan::scan::autoexpose::Exposures;
use nkscan::scan::meter::Metering;
use nkscan::scan::pass::Progress;
use nkscan::scan::window::Recipe;
use nkscan::scan::{frame, framing, profile};
use nkscan::session::Session;
use std::ops::ControlFlow;
use std::time::Duration;

/// Long enough for a coarse pass over a whole frame.
const COARSE_PASS: Duration = Duration::from_secs(300);

/// What the driver meters by: it moves the three channels by one factor only as it meters a positive.
pub fn metered_as(job: &Job) -> profile::Film {
    if job.holds() { profile::Film::Positive } else { loaded(job.film) }
}

/// One frame's exposures. nkscan's own crop on medium format leaves the bare film out, so a negative
/// that keeps its base is metered on what it scans, `laid` telling its film; any other on the frame as found.
pub async fn meter(
    session: &mut Session,
    recipe: &Recipe,
    (found, scanned, laid): (Rect, Rect, &[Rect]),
    metering: &Metering,
    whole: bool,
    on: impl FnMut(usize, Progress) -> ControlFlow<()>,
) -> Result<Exposures, Error> {
    if !whole {
        return Ok(frame::meter_frame_with(session, recipe, found, metering, on).await?);
    }
    framing::register(session, scanned).await?;
    let caps = session.capabilities();
    let read = metered_on(caps.identity.is_mf_scanner(), scanned, laid, Reach::of(caps).block);
    let windows = recipe.metering(caps).windows(caps, read)?;
    Ok(session.autoexpose_with(&windows, &Metering { format: None, ..*metering }, on).await?)
}

/// What of `scanned` the driver meters. On a medium format scanner it trims nothing and lays the brightest pixel on
/// full scale, the light past the film's end included, which the room never raises again: the film alone is read.
fn metered_on(medium_format: bool, scanned: Rect, laid: &[Rect], block: u32) -> Rect {
    if medium_format { room::film(scanned, laid, block) } else { scanned }
}

/// An exposure brought down, with the coarse level its last pass read, the share that pass was taken at,
/// the share kept, and the columns read for it, of how many.
pub struct Lowered {
    pub exposures: Exposures,
    pub level: f64,
    pub read: f64,
    pub kept: f64,
    pub columns: std::ops::Range<usize>,
    pub of: usize,
}

/// `exposures` brought down until all `area` holds has its room: the driver meters 35 mm film short of
/// the gaps between its frames, and lays the brightest it reads on full scale itself. None when no film was read.
pub async fn roomy(
    session: &mut Session,
    recipe: &Recipe,
    (area, frames): (Rect, &[Rect]),
    exposures: &Exposures,
    mut on: impl FnMut(Progress) -> ControlFlow<()>,
) -> Result<Option<Lowered>, Error> {
    let registered = framing::register(session, area).await?;
    let lowered = lowered(session, recipe, (area, frames), exposures, &mut on).await;
    // A table of perforation readings goes back as measured, or the next frame is placed by this one's.
    let restored = match session.frames_type2().cloned().filter(|_| registered) {
        Some(measured) => session.set_boundaries_type2_for_pass(&measured).await,
        None => Ok(()),
    };
    let lowered = lowered?;
    restored?;
    Ok(lowered)
}

async fn lowered(
    session: &mut Session,
    recipe: &Recipe,
    (area, frames): (Rect, &[Rect]),
    exposures: &Exposures,
    on: &mut impl FnMut(Progress) -> ControlFlow<()>,
) -> Result<Option<Lowered>, Error> {
    let caps = session.capabilities();
    let coarse = Recipe { dpi: caps.address.x_axis.optical_dpi / room::COARSE, infrared: false, ..recipe.metering(caps) };
    let least = caps.set_window.exposure.start;
    let mut windows = coarse.windows(caps, area)?;
    let mut samples = Samples::default();
    let mut share = 1.0;
    loop {
        let at = dimmed(exposures, share, least);
        at.apply(&mut windows);
        let pass = session.scan_pass_with(&windows, COARSE_PASS, &mut samples, &mut *on).await?;
        let image = pass.image(&samples)?;
        let of = image.stride;
        // A pass that stopped short of the film says nothing of it: a level of nothing would keep the exposure whole.
        let Some(columns) = room::read(room::on_film(area, frames, of), image.cols) else { return Ok(None) };
        let level = room::level(&image, columns.clone());
        let lowered = |kept: f64| Lowered { exposures: dimmed(exposures, kept, least), level, read: share, kept, columns, of };
        match room::step(share, level) {
            // The scanner's shortest exposure still clips: no lower one is there to read.
            Step::Again(next) if shown(&dimmed(exposures, next, least)) != shown(&at) => share = next,
            Step::Again(_) => return Ok(Some(lowered(share))),
            Step::Done(kept) => return Ok(Some(lowered(kept))),
        }
    }
}

/// One `share` of the three colours, so their balance holds; the infrared reads the dust alone.
fn dimmed(exposures: &Exposures, share: f64, least: u32) -> Exposures {
    let mut dimmed = exposures.clone();
    for channel in [Channel::Red, Channel::Green, Channel::Blue] {
        if let Some(exposure) = exposures.get(channel) {
            dimmed.set(channel, ((f64::from(exposure) * share) as u32).max(least.min(exposure)));
        }
    }
    dimmed
}

/// The lower of the two exposures on each channel: at it neither frame clips.
pub fn lowest(strip: &mut Exposures, frame: &Exposures) {
    for (channel, exposure) in frame.iter() {
        let held = strip.get(channel).unwrap_or(exposure);
        strip.set(channel, held.min(exposure));
    }
}

pub fn shown(exposures: &Exposures) -> Exposure {
    Exposure {
        red: exposures.get(Channel::Red),
        green: exposures.get(Channel::Green),
        blue: exposures.get(Channel::Blue),
        infrared: exposures.get(Channel::Infrared),
    }
}

/// The exposures an `earlier` strip was scanned at, its colours at least.
pub fn held(job: &Job, earlier: Option<Exposure>) -> Option<Exposures> {
    let exposure = earlier.filter(|_| job.holds())?;
    let mut exposures = Exposures::read(&[]);
    exposures.set(Channel::Red, exposure.red?);
    exposures.set(Channel::Green, exposure.green?);
    exposures.set(Channel::Blue, exposure.blue?);
    if let Some(infrared) = exposure.infrared {
        exposures.set(Channel::Infrared, infrared);
    }
    Some(exposures)
}

/// Whether a strip holding `held` reads its infrared anew: the roll's colours kept, the strip before it read without.
pub fn infrared_alone(job: &Job, held: Option<&Exposures>) -> bool {
    job.infrared() && held.is_some_and(|e| e.get(Channel::Infrared).is_none())
}

/// `strip` with the lowest infrared of a frame's `metered` exposures, its colours as they are.
pub fn lowest_infrared(strip: &mut Exposures, metered: &Exposures) {
    if let Some(infrared) = metered.get(Channel::Infrared) {
        strip.set(Channel::Infrared, strip.get(Channel::Infrared).map_or(infrared, |held| held.min(infrared)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Area, Film, Metered};
    use std::path::PathBuf;

    fn job(film: Film, metered: Metered) -> Job {
        Job {
            scanner: 0,
            film,
            metered,
            area: Area::default(),
            remove_dust: true,
            dpi: None,
            readings: 1,
            format: None,
            folder: PathBuf::new(),
            name: String::new(),
        }
    }

    fn exposures(red: u32, green: u32, infrared: u32) -> Exposures {
        let mut e = Exposures::read(&[]);
        e.set(Channel::Red, red);
        e.set(Channel::Green, green);
        e.set(Channel::Infrared, infrared);
        e
    }

    #[test]
    fn a_negative_is_metered_as_a_positive_and_framed_and_cleaned_as_itself() {
        for film in [Film::ColourNegative, Film::BlackAndWhite] {
            assert_eq!(metered_as(&job(film, Metered::default())), profile::Film::Positive);
            assert!(loaded(film).is_negative());
            assert!(metered_as(&job(film, Metered::Separately)).is_negative());
        }
        assert!(job(Film::ColourNegative, Metered::Together).holds() && !job(Film::ColourNegative, Metered::Separately).holds());
    }

    #[test]
    fn a_rolls_next_strip_takes_the_first_ones_exposure_whole_or_is_metered() {
        let exposure = Exposure { red: Some(900), green: Some(800), blue: Some(700), infrared: Some(70) };
        let next = job(Film::ColourNegative, Metered::Together);
        assert_eq!(held(&next, Some(exposure)).map(|e| shown(&e)), Some(exposure));
        assert!(!infrared_alone(&next, held(&next, Some(exposure)).as_ref()));
        // Twins: no earlier strip, and colours exposed apart, each strip metered.
        assert!(held(&next, None).is_none());
        assert!(held(&Job { metered: Metered::Separately, ..next.clone() }, Some(exposure)).is_none());
        // Infrared read now and not then: the colours kept, the infrared alone read anew; twin, a strip that reads none.
        let colours = Exposure { infrared: None, ..exposure };
        let kept = held(&next, Some(colours));
        assert_eq!(kept.as_ref().map(shown), Some(colours));
        assert!(infrared_alone(&next, kept.as_ref()));
        assert!(!infrared_alone(&Job { remove_dust: false, ..next }, kept.as_ref()));
    }

    fn kept_colours(colours: &Exposure) -> Exposures {
        let mut kept = Exposures::read(&[]);
        [(Channel::Red, colours.red), (Channel::Green, colours.green), (Channel::Blue, colours.blue)].into_iter().for_each(|(c, v)| kept.set(c, v.unwrap()));
        kept
    }

    #[test]
    fn a_strip_reading_its_infrared_alone_takes_the_lowest_and_keeps_its_colours() {
        let mut strip = exposures(900, 600, 0);
        strip.set(Channel::Blue, 300);
        let colours = Exposure { infrared: None, ..shown(&strip) };
        let mut kept = kept_colours(&colours);
        for frame in [exposures(500, 400, 90), exposures(2000, 100, 60)] {
            lowest_infrared(&mut kept, &frame);
        }
        assert_eq!(shown(&kept), Exposure { infrared: Some(60), ..colours });
        // Twin: the colours taken as the lowest would move with the frames read.
        let mut moved = kept_colours(&colours);
        lowest(&mut moved, &exposures(500, 400, 90));
        assert_ne!(Exposure { infrared: None, ..shown(&moved) }, colours);
    }

    #[test]
    fn a_medium_format_scanner_meters_the_film_alone_and_any_other_all_it_scans() {
        let frame = |top: u32| Rect { top, left: 0, bottom: top + 6021, right: 8964 };
        let laid = [frame(1000), frame(7500)];
        let scanned = Rect { top: 0, bottom: 7128, ..laid[0] };
        // The first frame's outer half and the light past the film's end are left out, in whole blocks.
        let read = metered_on(true, scanned, &laid, 36);
        assert!(read.top >= 1000 + 6021 / 2 && read.bottom == scanned.bottom && (read.bottom - read.top) % 36 == 0, "{read:?}");
        // Twin: the 35 mm path sends the window it always did, which holds that end.
        assert_eq!(metered_on(false, scanned, &laid, 36), scanned);
        assert_ne!(read, scanned);
    }

    #[test]
    fn a_lower_exposure_keeps_the_colours_balance_and_the_infrared() {
        let mut metered = exposures(900, 600, 70);
        metered.set(Channel::Blue, 300);
        let dim = |share| shown(&dimmed(&metered, share, 50));
        assert_eq!(dim(0.5), Exposure { red: Some(450), green: Some(300), blue: Some(150), infrared: Some(70) });
        assert_eq!(dim(1.0), shown(&metered));
        // The scanner's shortest exposure bounds it, so a film that clips even there ends the reading.
        assert_eq!(dim(0.01), Exposure { red: Some(50), green: Some(50), blue: Some(50), infrared: Some(70) });
        assert_eq!(dim(0.01), dim(0.005));
        // Twin: above that bound, half the share is another exposure to read.
        assert_ne!(dim(0.5), dim(0.25));
    }

    #[test]
    fn the_strip_takes_each_channels_lowest_exposure() {
        let (dense, thin) = (exposures(900, 500, 70), exposures(600, 800, 90));
        let mut strip = dense.clone();
        lowest(&mut strip, &thin);
        assert_eq!(shown(&strip), Exposure { red: Some(600), green: Some(500), blue: None, infrared: Some(70) });
        // Twin: the first frame's exposure kept for the strip clips the thinner frame's red.
        assert!(dense.get(Channel::Red) > thin.get(Channel::Red) && shown(&dense) != shown(&strip));
    }
}
