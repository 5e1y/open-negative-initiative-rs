//! The scanners attached to this machine, driven through nkscan. Its Nikon colour profiles are never
//! asked for: their licence lets no one ship them, and a LinearRaw file needs none.

use crate::area::{self, Reach};
use crate::depth;
use crate::metering::{held, infrared_alone, lowest, lowest_infrared, meter, metered_as, roomy, shown};
use crate::{Area, Choice, Dust, Error, Event, Film, Job, Place, Review, Scanners, Strip, file, preview, room};
use nkscan::device::{self, Device};
use nkscan::protocol::data::{FrameTable, Rect};
use nkscan::protocol::decode::{Image, Samples, filled_columns};
use nkscan::protocol::window::Channel;
use nkscan::scan::clean::clean_frame;
use nkscan::scan::focus::{Focus, Focused};
use nkscan::scan::frame::{self, Options, Phase};
use nkscan::scan::framing::{self, Discovery};
use nkscan::scan::meter::Metering;
use nkscan::scan::pass::{Pass, Progress};
use nkscan::scan::profile;
use nkscan::scan::window::Recipe;
use nkscan::session::Session;
use pollster::block_on;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

/// Keeps the devices last listed, so a job names one by its place.
#[derive(Default)]
pub struct Coolscan {
    listed: Mutex<Vec<Device>>,
}

impl From<nkscan::error::Error> for Error {
    fn from(e: nkscan::error::Error) -> Self {
        match e {
            nkscan::error::Error::Cancelled => Error::Cancelled,
            nkscan::error::Error::NotFound => Error::Gone,
            e => Error::Scanner(e.to_string()),
        }
    }
}

impl Scanners for Coolscan {
    fn list(&self) -> Vec<String> {
        let found = block_on(device::list());
        let names = found.iter().map(Device::name).collect();
        *self.listed.lock().unwrap_or_else(PoisonError::into_inner) = found;
        names
    }

    fn scan(&self, job: &Job, stop: &AtomicBool, review: Review, on: &mut dyn FnMut(Event)) -> Result<(), Error> {
        block_on(async {
            let mut session = self.open(job.scanner).await?;
            let scanned = strip(&mut session, job, stop, review, on).await;
            // Closed on every path, so a pass stopped halfway never holds the next session up.
            let closed = session.close().await;
            scanned?;
            Ok(closed?)
        })
    }

    fn eject(&self, scanner: usize) -> Result<bool, Error> {
        block_on(async {
            let mut session = self.open(scanner).await?;
            let ejected = session.eject().await;
            let closed = session.close().await;
            let ejected = ejected?;
            closed?;
            Ok(ejected)
        })
    }
}

impl Coolscan {
    async fn open(&self, scanner: usize) -> Result<Session, Error> {
        let device = self.listed.lock().unwrap_or_else(PoisonError::into_inner).get(scanner).cloned();
        let transport = device.ok_or(Error::Gone)?.open().await?;
        Ok(Session::open(transport).await?)
    }
}

/// The film as it is, whatever the exposure is metered as: the search for frames looks for a negative's
/// clear gaps, and the cleaning knows each film's dyes.
pub fn loaded(film: Film) -> profile::Film {
    match film {
        Film::ColourNegative => profile::Film::Negative,
        Film::BlackAndWhite => profile::Film::MonochromeNegative,
    }
}

/// The film each frame's scan holds. A table of perforation readings already gives the whole opening,
/// and a start moved off it reads black; with no table of rectangles none can be moved.
fn areas(session: &Session, found: &Discovery, (frames, left_out): (&[Rect], &[Rect]), area: Area) -> Vec<Rect> {
    match (&found.table, area) {
        (FrameTable::Boundary(_), Area::Whole) if session.frames().is_some() => area::whole(frames, left_out, &Reach::of(session.capabilities())),
        _ => frames.to_vec(),
    }
}

fn fraction(p: Progress) -> f32 {
    if p.total == 0 { 0.0 } else { (p.bytes as f64 / p.total as f64).min(1.0) as f32 }
}

fn going(stop: &AtomicBool) -> ControlFlow<()> {
    if stop.load(Ordering::Relaxed) { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
}

/// A feeder or a cartridge holds its film behind the gate until it is told to take it in.
async fn film_in(session: &mut Session) -> Result<bool, Error> {
    if session.media_loaded().await? {
        return Ok(true);
    }
    if !session.load().await? {
        return Ok(false);
    }
    session.refresh().await?;
    Ok(session.media_loaded().await?)
}

/// The frames found that no choice names, told by their place: a moved frame lies elsewhere than it was found.
fn left_out(found: &[Rect], choices: &[Choice]) -> Vec<Rect> {
    found.iter().enumerate().filter(|(i, _)| choices.iter().all(|c| c.frame != *i)).map(|(_, f)| *f).collect()
}

/// Where each strip's film goes on for certain: from one of its `chosen` frames to the next, as one left out may be
/// no frame at all; a frame chosen alone on its strip goes by the frames found around it.
fn laid(chosen: &[Rect], left_out: &[Rect]) -> Vec<Rect> {
    let alone = |f: &&Rect| chosen.iter().filter(|c| room::beside(c, f)).count() == 1;
    chosen.iter().chain(left_out.iter().filter(alone)).copied().collect()
}

/// The columns of a pass that hold data, which the scanner pads with zeros where its film ran out; none when it gave
/// nothing, whatever blocks it counts.
fn filled(planes: &[&[u16]], rows: usize, cols: usize) -> Option<usize> {
    Some(filled_columns(planes, rows, cols)).filter(|&width| width > 0)
}

async fn strip(session: &mut Session, job: &Job, stop: &AtomicBool, review: Review<'_>, on: &mut dyn FnMut(Event)) -> Result<(), Error> {
    let scanner = session.capabilities().identity.product.clone();
    // Asked before the film moves, as the recipe below: a roll whose exposure is out of reach costs no pass.
    let earlier = file::earlier(job, &scanner)?;
    if !film_in(session).await? {
        return Err(Error::NoFilm);
    }
    session.stage().await?;
    let recipe = Recipe::new(session.capabilities(), job.dpi, job.readings, false, job.infrared());
    // Asked before the film moves: a setting the scanner refuses costs no pass.
    recipe.supported(session.capabilities())?;

    let film = loaded(job.film);
    let mut samples = Samples::default();
    on(Event::FindingFrames { fraction: 0.0 });
    let found = framing::discover_with(session, job.format, film, &mut samples, |p| {
        on(Event::FindingFrames { fraction: fraction(p) });
        going(stop)
    })
    .await?;
    if found.frames.is_empty() {
        return Err(Error::NoFrames);
    }
    if let Some(bits) = depth::asked(&recipe, session.capabilities(), found.frames[0])? {
        on(Event::Depth(bits));
    }
    let columns = found.column_addresses.as_deref().unwrap_or_default();
    let rows = found.row_addresses.as_deref().unwrap_or_default();
    let pass = found.thumbnail.as_ref().filter(|_| !columns.is_empty() && !rows.is_empty());
    let places: Vec<Place> = pass.iter().flat_map(|_| &found.frames).map(|f| preview::place(f, columns, rows)).collect();
    let picture = pass.map(|pass| pictured(&samples, pass, &places)).transpose()?.flatten();
    let looked = Strip { places: if picture.is_some() { places } else { Vec::new() }, preview: picture, frames: found.frames.len() };
    let choices = review(looked).ok_or(Error::Cancelled)?;
    let y = session.capabilities().address.y_axis.address_range;
    // Moved before they are widened, so two frames still never share film.
    let frames = preview::chosen(&found.frames, &choices, columns, (y.start, y.last));
    let left_out = left_out(&found.frames, &choices);
    let laid = laid(&frames, &left_out);
    if frames.is_empty() {
        return Err(Error::NoFrames);
    }

    let metering = Metering { format: job.format, base_density: found.base_density, ..Metering::new(metered_as(job)) };
    let areas = areas(session, &found, (&frames, &left_out), job.area);
    // Only nkscan's own metering puts a table of perforation readings back; its crop there holds the bare film.
    let whole = job.holds() && matches!(found.table, FrameTable::Boundary(_));
    // One exposure for the strip, so its frames are read together; metered on all of them first, as
    // a dense frame's own would clip a thinner one.
    let mut exposures = held(job, earlier);
    // A strip read with infrared after strips read without keeps the roll's colours, its infrared alone metered.
    let infrared = infrared_alone(job, exposures.as_ref());
    let metered = if exposures.is_some() && !infrared { 0 } else { frames.len() };
    if exposures.is_some() {
        on(Event::Kept);
    }
    for (i, (&rect, &area)) in frames.iter().zip(&areas).take(metered).enumerate() {
        if going(stop).is_break() {
            return Err(Error::Cancelled);
        }
        let metered = meter(session, &recipe, (rect, area, &laid), &metering, whole, |_, p| {
            on(Event::Metering { frame: i + 1, fraction: fraction(p) });
            going(stop)
        })
        .await?;
        if let Some(strip) = exposures.as_mut().filter(|_| infrared) {
            lowest_infrared(strip, &metered);
            continue;
        }
        let strip = exposures.get_or_insert_with(|| metered.clone());
        lowest(strip, &metered);
        if job.holds() {
            let room = roomy(session, &recipe, (area, &laid), strip, |p| {
                on(Event::Metering { frame: i + 1, fraction: fraction(p) });
                going(stop)
            })
            .await?
            .ok_or(Error::Empty { frame: i + 1 })?;
            on(Event::Room { frame: i + 1, metered: shown(&metered), level: room.level, read: room.read, kept: room.kept, strip: shown(&room.exposures), columns: room.columns, of: room.of });
            *strip = room.exposures;
        }
    }
    if let Some(exposures) = &exposures {
        on(Event::Metered(shown(exposures)));
    }

    let shot = file::Shot { scanner, film: job.film, metered: job.metered, exposure: exposures.as_ref().map(shown).unwrap_or_default() };
    let mut number = file::next(&job.folder, &job.name);
    for (i, &rect) in areas.iter().enumerate() {
        if going(stop).is_break() {
            return Err(Error::Cancelled);
        }
        // nkscan's own clean takes the film metered as, and its failure loses the scan: it runs apart.
        let options = Options { exposures: exposures.as_ref(), metering, clean: false, focus: Focus::default() };
        let scanned = frame::scan_frame_with(session, &recipe, rect, options, &mut samples, |phase, p| {
            if phase == Phase::Scan {
                on(Event::Scanning { frame: i + 1, fraction: fraction(p) });
            }
            going(stop)
        })
        .await?;
        let pass = scanned.pass;
        // Read before the cleaning, which rebuilds pixels.
        let width = filled(&rgb(&samples, &pass)?, pass.rows, pass.cols).ok_or(Error::Empty { frame: i + 1 })?;
        let dust = match job.infrared() {
            false => Dust::Left,
            // The calibration comes before any pixel is rebuilt, so a failure leaves the scan whole.
            true => match clean_frame(&mut samples, &pass, session.capabilities().identity.model(), film) {
                Ok(_) => Dust::Removed,
                Err(_) => Dust::Failed,
            },
        };
        let frame = file::Frame { planes: rgb(&samples, &pass)?, width, height: pass.rows, stride: pass.cols, dpi: pass.layout.dpi };
        let (path, taken) = file::add(&job.folder, &job.name, number, &frame, &shot).map_err(Error::Disk)?;
        number = taken + 1;
        on(Event::Saved { frame: i + 1, path, dust, whole: pass.complete, focused: scanned.focused != Focused::NotReached });
    }
    Ok(())
}

fn pictured(samples: &Samples, pass: &Pass, places: &[Place]) -> Result<Option<crate::Preview>, Error> {
    let image: Image = pass.image(samples)?;
    let Some(width) = preview::width(image.cols, places, image.stride) else { return Ok(None) };
    let full = if (1..16).contains(&image.bits) { (1 << image.bits) - 1 } else { u16::MAX };
    Ok(Some(preview::picture(rgb(samples, pass)?, width, image.rows, image.stride, full)))
}

/// The stream's channel order is the scanner's own: each plane is found by its name.
fn rgb<'a>(samples: &'a Samples, pass: &Pass) -> Result<[&'a [u16]; 3], Error> {
    let order: Vec<Channel> = pass.layout.colors().map(Channel::from).collect();
    let plane = |channel: Channel| {
        let at = order.iter().position(|&c| c == channel);
        at.and_then(|at| samples.colors.get(at)).map(Vec::as_slice).ok_or_else(|| Error::Scanner(format!("the scan holds no {channel:?} channel")))
    };
    Ok([plane(Channel::Red)?, plane(Channel::Green)?, plane(Channel::Blue)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two strips side by side, three frames on each.
    fn found() -> Vec<Rect> {
        let frame = |left: u32, n: u32| Rect { top: 1000 + n * 6200, left, bottom: 6760 + n * 6200, right: left + 3600 };
        (0..3).map(|n| frame(600, n)).chain((0..3).map(|n| frame(5400, n))).collect()
    }

    /// The film known on the strips whose `frames` are chosen, each moved along by 500 lines.
    fn known(frames: &[usize]) -> (Vec<Rect>, Vec<Rect>) {
        let found = found();
        let chosen: Vec<Rect> = frames.iter().map(|&i| Rect { top: found[i].top + 500, bottom: found[i].bottom + 500, ..found[i] }).collect();
        let choices: Vec<Choice> = frames.iter().map(|&frame| Choice { frame, moved: 10 }).collect();
        let laid = laid(&chosen, &left_out(&found, &choices));
        (chosen, laid)
    }

    #[test]
    fn a_frame_chosen_alone_on_its_strip_goes_by_the_frames_found_there() {
        let found = found();
        // One on each strip: each goes by its own strip's, and lies where it was moved.
        let (chosen, laid) = known(&[1, 4]);
        assert_eq!(laid, [chosen[0], chosen[1], found[0], found[2], found[3], found[5]]);
        for area in &chosen {
            let widened = Rect { top: area.top - 60, bottom: area.bottom + 60, ..*area };
            assert_eq!(room::on_film(widened, &laid, 588), 0..588);
            // Twin: by the chosen frames alone it has none beside it, and its gaps are left out.
            assert_eq!(room::on_film(widened, &chosen, 588), 6..582);
        }
        // Two on one strip and one on the other: the two alone, then the other's.
        let (chosen, laid) = known(&[0, 1, 5]);
        assert_eq!(laid, [chosen[0], chosen[1], chosen[2], found[3], found[4]]);
        // Every frame chosen leaves none out.
        let (chosen, laid) = known(&[0, 1, 2, 3, 4, 5]);
        assert_eq!(laid, chosen);
    }

    #[test]
    fn a_pass_padded_with_zeros_from_end_to_end_gave_nothing() {
        let (rows, cols) = (4, 10);
        let plane = |from: usize| (0..rows * cols).map(|i| u16::from(i % cols < from) * 900).collect::<Vec<u16>>();
        let (dark, part) = (plane(0), plane(7));
        assert_eq!(filled(&[&dark, &dark, &dark], rows, cols), None);
        // Twin: one channel's columns are enough to make a scan, as wide as they go.
        assert_eq!(filled(&[&dark, &part, &dark], rows, cols), Some(7));
    }
}
